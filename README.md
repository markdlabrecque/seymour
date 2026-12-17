# Seymour

`develop` is the working branch, where changes land. `main` is kept for releases.

## Running Seymour

```sh
scripts/start
```

This one command runs the site for daily use, at http://localhost:8000. It:

1. starts the database and waits until it is healthy;
2. builds the app, and the pages when they have changed;
3. makes a [backup](#backups) if the newest is over a day old, or if the database needs updating;
4. updates the database. If the backup fails, it stops before this;
5. runs the server and the queue worker, which makes the small copies of uploaded images.

While it runs, it restarts the queue worker if that stops, and makes a backup when the newest is over a day old. Debug mode is off, whatever `.env` says. Press Ctrl+C to stop the server and worker; the database keeps running. After updating the code, stop it and start it again.

It needs Docker, the Rust toolchain and the Node version in `package.json`. The first time, set up `.env`, then add yourself from a second terminal once the site is running:

```sh
cp .env.example .env                 # DATABASE_URL already points at 127.0.0.1:5433
cargo run -- key:generate            # set APP_KEY
scripts/start
cargo run -- user:create --name "Ada" --email ada@example.com   # asks for a password
```

The port is `SERVER_PORT` in `.env`, 8000 unless set.

## Local development

Seymour runs its own PostgreSQL in Docker, defined in [compose.yaml](compose.yaml). The container is `seymour-postgres` and it listens on `127.0.0.1:5433`, so it can run next to any other PostgreSQL on 5432. CI uses the same `postgres:18-alpine` image.

To work on the code, with the server and worker rebuilt as you edit, stop `scripts/start` and run:

```sh
docker compose up -d --wait          # start the database and wait until it is healthy
cargo run -- migrate                 # create or update the tables
npm install
npm run dev                          # server, queue worker and Vite, at http://localhost:8000
```

The site's name, in the header, page titles, link previews and the feed, is set under Admin → Settings. Until it is saved there it is `APP_NAME`, which emails and the terminal keep using. If your `.env` still has `APP_NAME=Laravel`, change it to `APP_NAME=Seymour`.

Published dates show their day in the site's time zone, `SITE_TIMEZONE` (an IANA name such as `Europe/London`). Left empty, it is the server's own zone, or UTC when that can't be read. An unknown name stops the app at start.

Use `laravel <command>` in place of `cargo run -- <command>` if you have the `laravel` CLI installed. Without a `.env`, the app assumes production and `migrate` refuses to run.

`scripts/check` and `cargo test` use the same PostgreSQL. Tests run in numbered databases alongside `laravel`, named `laravel_<checkout>_N`, where `<checkout>` is a hash of the checkout's path. Two worktrees can therefore run their tests at the same time.

The test databases stay between runs, also after you delete a worktree. To remove them all, run this while no tests are running. The next test run creates the ones it needs.

```sh
docker exec seymour-postgres sh -c "psql -U postgres -Atc \"select datname from pg_database where datname ~ '^laravel_[0-9a-f]{16}_'\" | xargs -r -n1 dropdb -U postgres"
```

### Passwords

Editors change their own password on the account page, `/admin/account`, which opens from their name in the admin header. It asks for the current password, and signs them out on their other devices.

For a forgotten password, set a new one from the console:

```sh
cargo run -- user:password ada@example.com   # asks for the new password
```

This signs the editor out on every device.

To stop the database, run `docker compose stop`. Your data stays in the named volume `seymour-postgres` and comes back with `docker compose up -d`. To wipe it, run `docker compose down -v`, which removes the container and the volume, then run the migrations again.

## Backups

```sh
scripts/backup              # one dated backup of all content and images
scripts/restore             # list the backups
scripts/restore <name>      # put one back
```

The admin's Account page shows when the last backup was made, and every admin page warns when it is more than two days old, missing, or cannot be checked.

`scripts/backup` can run while the site is running. It dumps the database inside the compose container and copies every file under `storage/app`. Each file is stored once and shared by every backup that uses it, so a new backup costs little more than the database. It keeps the newest 30 and removes files that none of them use.

Backups go to `~/seymour-backups`, readable only by you. Set `BACKUP_DIR` in `.env` to use another folder outside the checkout. It must be empty or already hold Seymour backups. Set `BACKUP_COPY_DIR` to keep a second copy, for example on another drive. The folder has to exist: if it is missing, such as when the drive is unplugged, the backup still succeeds and warns, and the next one catches the copy up.

`scripts/restore <name>` checks the backup, asks before it replaces anything, and backs up the current state first. It then restores into a new database, checks its row counts and images, and only then swaps it in. A damaged backup or a failure leaves the site as it was. To restore from the second copy, pass the path of a backup in it, such as `scripts/restore /mnt/drive/seymour/2026-01-31T18-00-00Z`.

Stop editing while a restore runs, because later changes are lost. If the site is running, the first page it loads afterwards may show an error; reload it. If Seymour was updated after the backup was taken, stop it and run `scripts/start` again, or run `cargo run -- migrate`. If a restore is killed part way, for example by a power cut, files it had moved aside stay in `storage/app.previous`; both scripts stop until that folder is dealt with.

Not backed up: `.env` (including `APP_KEY`), logs and the code. Keep a copy of `.env` somewhere safe. Backups are not encrypted.

## Licence

Seymour is licensed under the MIT License. See [LICENSE](LICENSE).

The site serves its own copies of Instrument Sans and Instrument Serif, which are under the SIL Open Font License. The build puts their licence text in `public/build/licences/`.

### Starter code

Seymour began from the Laravel for Rust application starter, which is also MIT-licensed, and some of that code remains. Laravel's copyright notice and licence text are kept unchanged in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
