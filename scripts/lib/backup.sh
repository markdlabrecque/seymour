# shellcheck shell=bash
# Shared by scripts/backup and scripts/restore. A backup folder holds:
#   files/<sha256>         every stored file once, shared by all backups
#   <time>/database.dump   pg_dump, custom format
#   <time>/files.tsv       sha256 and path under storage/app, one file per line
#   <time>/rows.tsv        table and row count, read from the dump itself
#   <time>/missing.txt     images the database names that were already gone from disk
#   <time>/checksums       sha256 of the four files above
#   <time>/created         local time, for the list
# Written for bash 3.2 too, so no associative arrays or mapfile.

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd -P)
KEEP=30
MARKER=.seymour-backups

# Restored images keep the permissions the app itself would give them; everything else is private.
APP_UMASK=$(umask)
umask 077

say() { printf '%s\n' "$*"; }
warn() { printf 'warning: %s\n' "$*" >&2; }
die() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

if command -v sha256sum >/dev/null; then
    sha() { sha256sum "$@"; }
else
    sha() { shasum -a 256 "$@"; }
fi

hash_of() { sha <"$1" | cut -c1-64; }

# A variable from the shell wins over `.env`, as it does for the app, even when it is empty.
setting() {
    local name=$1 value=''
    if [[ -n ${!name+set} ]]; then
        printf '%s' "${!name}"
        return
    fi
    if [[ -f $ROOT/.env ]]; then
        value=$(sed -n "s/^[[:space:]]*\(export[[:space:]]\{1,\}\)\{0,1\}$name[[:space:]]*=[[:space:]]*//p" "$ROOT/.env" | tail -n 1)
    fi
    value=${value%$'\r'}
    case $value in
        \"*) value=${value#\"} && value=${value%%\"*} ;;
        \'*) value=${value#\'} && value=${value%%\'*} ;;
        *) value=${value%%[[:space:]]#*} && value=${value%"${value##*[![:space:]]}"} ;;
    esac
    printf '%s' "$value"
}

# A folder setting as an absolute path.
folder() {
    local path=$1
    case $path in
        \~) path=$HOME ;;
        \~/*) path=$HOME/${path#??} ;;
        /*) ;;
        *) path=$ROOT/$path ;;
    esac
    printf '%s' "${path%/}"
}

# Sets DB_NAME, DB_USER and DB_CONTAINER. The URL holds a password, so it is never printed.
connect() {
    local url rest authority host port published
    url=$(setting DATABASE_URL)
    [[ $url == postgres://* || $url == postgresql://* ]] || die "DATABASE_URL in .env must be a postgres:// address"
    rest=${url#*://}
    rest=${rest%%\?*}
    authority=${rest%/*}
    DB_NAME=${rest##*/}
    DB_USER=postgres
    if [[ $authority == *@* ]]; then
        DB_USER=${authority%@*}
        DB_USER=${DB_USER%%:*}
        authority=${authority##*@}
    fi
    port=5432
    host=$authority
    if [[ $authority =~ ^(.*):([0-9]+)$ ]]; then
        host=${BASH_REMATCH[1]}
        port=${BASH_REMATCH[2]}
    fi
    [[ $DB_NAME =~ ^[A-Za-z0-9_-]+$ && $DB_USER =~ ^[A-Za-z0-9_-]+$ ]] ||
        die "DATABASE_URL needs a plain database and user name"

    command -v docker >/dev/null || die "docker is not installed"
    DB_CONTAINER=$(setting SEYMOUR_DB_CONTAINER)
    if [[ -z $DB_CONTAINER ]]; then
        DB_CONTAINER=$(cd "$ROOT" && docker compose ps -q postgres) || die "docker compose could not look for the database"
    fi
    [[ -n $DB_CONTAINER ]] || die "the database is not running; start it with: docker compose up -d --wait"

    # The dump runs inside the container, so the app must be using that container's server.
    published=$(docker port "$DB_CONTAINER" 5432/tcp) || die "the database container is not running"
    case $host in
        localhost | 127.0.0.1 | '[::1]') ;;
        *) die "DATABASE_URL points at another computer, not the compose database" ;;
    esac
    printf '%s\n' "$published" | grep -q ":$port\$" ||
        die "DATABASE_URL uses port $port, which the compose database does not publish"
}

# Local connections inside the container need no password.
sql() {
    local database=$1
    shift
    # No `-i`: psql would swallow the input of a loop that calls this.
    docker exec "$DB_CONTAINER" psql -X -q -v ON_ERROR_STOP=1 -U "$DB_USER" -d "$database" "$@"
}

database_exists() {
    local found
    found=$(sql postgres -At -c "select 1 from pg_database where datname = '$1'") ||
        die "could not reach the database"
    [[ $found == 1 ]]
}

storage_dir() {
    printf '%s/storage/app' "${APP_BASE_PATH:-$ROOT}"
}

# Creates a backup folder, or takes over an empty one. Pruning deletes from it, so a folder that
# holds anything else is refused.
claim_folder() {
    local dir=$1
    case $dir/ in
        "$ROOT"/* | "$(storage_dir)"/*)
            warn "$dir is inside the site's own folder; choose one outside it"
            return 1
            ;;
    esac
    mkdir -p "$dir" || return 1
    if [[ ! -f $dir/$MARKER ]]; then
        if [[ -n $(ls -A "$dir") ]]; then
            warn "$dir is not empty and is not a Seymour backup folder"
            return 1
        fi
        : >"$dir/$MARKER" || return 1
    fi
    chmod 700 "$dir" || warn "could not make $dir readable only by you"
    mkdir -p "$dir/files"
}

# One backup or restore at a time, so that pruning never races a copy.
lock() {
    local held=$1/.lock owner
    if ! mkdir "$held" 2>/dev/null; then
        owner=$(cat "$held/pid" 2>/dev/null || true)
        if [[ -z $owner ]] || kill -0 "$owner" 2>/dev/null; then
            die "another backup or restore is running (if not, remove $held)"
        fi
        rm -rf "$held"
        mkdir "$held" || die "another backup or restore is running"
    fi
    echo $$ >"$held/pid"
    LOCK=$held
}

unlock() {
    if [[ -n ${LOCK:-} ]]; then
        rm -rf "$LOCK"
    fi
}

open_backup_folder() {
    local setting_value
    setting_value=$(setting BACKUP_DIR)
    BACKUPS=$(folder "${setting_value:-$HOME/seymour-backups}")
    claim_folder "$BACKUPS" || die "cannot use the backup folder"
    lock "$BACKUPS"
}

# Finished backups in a folder, oldest first.
backups_in() {
    local path
    for path in "$1"/20??-??-??T??-??-??Z*; do
        if [[ -f $path/checksums ]]; then
            printf '%s\n' "${path##*/}"
        fi
    done | LC_ALL=C sort
}

# The hashes of the stored files whose contents still match their names.
sound_objects() {
    (cd "$1" && find . -type f -name '[0-9a-f]*' -exec "${BASH}" -c '
        if command -v sha256sum >/dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi' _ {} +) |
        awk '{ name = $2; sub(/^\.\//, "", name); if (name == $1) print name }'
}

# Reads a dump's data as text and prints `rows <table> <count>` for each table and
# `file <path>` for each file the media table names.
read_dump() {
    docker exec -i "$DB_CONTAINER" pg_restore --data-only -f - <"$1" | awk -F '\t' '
        /^COPY / {
            split($0, words, " ")
            table = words[2]
            columns = $0
            sub(/^[^(]*\(/, "", columns)
            sub(/\) FROM stdin;$/, "", columns)
            count = split(columns, names, ", ")
            split("", at)
            for (i = 1; i <= count; i++) at[names[i]] = i
            copying = 1
            rows = 0
            next
        }
        copying && $0 == "\\." {
            print "rows\t" table "\t" rows
            copying = 0
            next
        }
        copying {
            rows++
            if (table != "public.media") next
            root = $(at["disk"]) == "public" ? "public/" : "private/"
            print "file\t" root $(at["path"])
            variants = $(at["variants"])
            while (match(variants, /: "[^"]*"/)) {
                print "file\t" root substr(variants, RSTART + 3, RLENGTH - 4)
                variants = substr(variants, RSTART + RLENGTH)
            }
        }
    '
}

# One attempt at filling $1 with a backup. Sets UNREAD if a file vanished while it was read.
# Never call it as a condition: that would turn off `set -e` inside it.
attempt_backup() {
    local into=$1 app found hash path stored
    app=$(storage_dir)
    UNREAD=no

    # The dump comes first: every file it names was stored before its row, so the copy has it.
    docker exec "$DB_CONTAINER" pg_dump -U "$DB_USER" -d "$DB_NAME" --format=custom >"$into/database.dump" ||
        die "the database dump failed"
    read_dump "$into/database.dump" >"$into/.contents" || die "the database dump cannot be read back"
    awk -F '\t' '$1 == "rows" { print $2 "\t" $3 }' "$into/.contents" >"$into/rows.tsv"

    : >"$into/.hashed"
    if [[ -d $app ]]; then
        (cd "$app" && find . -type f ! -name .gitignore -exec "${BASH}" -c '
            if command -v sha256sum >/dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi' _ {} +) \
            >"$into/.hashed" || {
            UNREAD=yes
            return 0
        }
    fi
    grep -q '^\\' "$into/.hashed" && die "a file name under storage/app holds a backslash or newline"

    sound_objects "$BACKUPS/files" >"$into/.sound"
    : >"$into/files.tsv"
    while read -r hash path; do
        path=${path#./}
        if ! grep -qx "$hash" "$into/.sound"; then
            stored=$BACKUPS/files/.incoming
            cp "$app/$path" "$stored" || {
                UNREAD=yes
                return 0
            }
            # Named by what was copied, in case the file changed since it was hashed.
            hash=$(hash_of "$stored")
            mv -f "$stored" "$BACKUPS/files/$hash"
            printf '%s\n' "$hash" >>"$into/.sound"
        fi
        printf '%s\t%s\n' "$hash" "$path" >>"$into/files.tsv"
    done <"$into/.hashed"

    awk -F '\t' '
        FNR == NR { have[$2] = 1; next }
        $1 == "file" && !($2 in have) { print $2 }
    ' "$into/files.tsv" "$into/.contents" >"$into/missing.txt"
    rm "$into/.contents" "$into/.hashed" "$into/.sound"
}

# Makes a backup in $BACKUPS and sets BACKUP_NAME. The folder must be open.
make_backup() {
    local app name partial tries=0 suffix=1 stamp
    app=$(storage_dir)
    [[ ! -e $app.previous ]] ||
        die "$app.previous holds files from an interrupted restore; move back what you need, then remove it"
    rm -rf "$BACKUPS"/.partial-* "$BACKUPS/files/.incoming"

    stamp=$(date -u +%Y-%m-%dT%H-%M-%SZ)
    name=$stamp
    while [[ -e $BACKUPS/$name ]]; do
        suffix=$((suffix + 1))
        name=$stamp-$suffix
    done
    partial=$BACKUPS/.partial-$name
    mkdir "$partial"

    while :; do
        tries=$((tries + 1))
        attempt_backup "$partial"
        if [[ $UNREAD == yes ]]; then
            [[ $tries -lt 3 ]] || die "files under storage/app could not be copied"
        else
            # An image removed mid-backup is gone from a second dump too.
            [[ -s $partial/missing.txt && $tries -lt 3 ]] || break
        fi
    done
    if [[ -s $partial/missing.txt ]]; then
        warn "these images are in the database but not on disk, so no backup can hold them:"
        sed 's/^/  /' "$partial/missing.txt" >&2
    fi

    date '+%Y-%m-%d %H:%M' >"$partial/created"
    (cd "$partial" && sha database.dump files.tsv rows.tsv missing.txt >checksums)
    sync
    mv "$partial" "$BACKUPS/$name"
    BACKUP_NAME=$name
}

# Keeps the newest $KEEP backups and the files they use.
prune() {
    local dir=$1 names total name used
    names=$(backups_in "$dir")
    total=$(printf '%s\n' "$names" | grep -c . || true)
    if [[ $total -gt $KEEP ]]; then
        for name in $(printf '%s\n' "$names" | head -n $((total - KEEP))); do
            rm -rf "${dir:?}/$name"
        done
    fi

    used=$dir/.used
    : >"$used"
    for name in $(backups_in "$dir"); do
        # Without one backup's list there is no telling which files it needs.
        cut -f1 "$dir/$name/files.tsv" >>"$used" || {
            rm "$used"
            return 1
        }
    done
    for name in "$dir"/files/*; do
        if [[ -f $name ]] && ! grep -qx "${name##*/}" "$used"; then
            rm "$name"
        fi
    done
    rm "$used"
}

# Brings $1 up to date with every backup in $BACKUPS.
mirror_into() {
    local copy=$1 name hash sound
    claim_folder "$copy" || return 1
    rm -rf "$copy"/.partial-* "$copy/files/.incoming"
    sound=$copy/.sound
    sound_objects "$copy/files" >"$sound"
    for name in $(backups_in "$BACKUPS"); do
        for hash in $(cut -f1 "$BACKUPS/$name/files.tsv"); do
            if ! grep -qx "$hash" "$sound"; then
                cp "$BACKUPS/files/$hash" "$copy/files/.incoming"
                [[ $(hash_of "$copy/files/.incoming") == "$hash" ]]
                mv -f "$copy/files/.incoming" "$copy/files/$hash"
                printf '%s\n' "$hash" >>"$sound"
            fi
        done
        if [[ ! -f $copy/$name/checksums ]]; then
            rm -rf "${copy:?}/$name"
            cp -R "$BACKUPS/$name" "$copy/.partial-$name"
            mv "$copy/.partial-$name" "$copy/$name"
        fi
    done
    rm "$sound"
}

# Copies to BACKUP_COPY_DIR if one is set. It never fails the backup, which is already safe.
second_copy() {
    local prune_after=$1 copy status
    copy=$(setting BACKUP_COPY_DIR)
    [[ -n $copy ]] || return 0
    copy=$(folder "$copy")
    # Not created: a missing folder is usually a drive that isn't plugged in.
    if [[ ! -d $copy ]]; then
        warn "BACKUP_COPY_DIR $copy does not exist, so there is no second copy"
        return 0
    fi
    if [[ $copy -ef $BACKUPS ]]; then
        warn "BACKUP_COPY_DIR is the backup folder itself, so there is no second copy"
        return 0
    fi

    # A separate shell, so that the first failed step ends the copy and nothing else.
    set +e
    (
        set -e
        mirror_into "$copy"
        if [[ $prune_after == prune ]]; then
            prune "$copy"
        fi
    )
    status=$?
    set -e
    if [[ $status -ne 0 ]]; then
        warn "the second copy in $copy is not complete"
    else
        say "Second copy in $copy"
    fi
}
