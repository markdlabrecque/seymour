# Seymour

## Local development

Seymour runs its own PostgreSQL in Docker, defined in [compose.yaml](compose.yaml). The container is `seymour-postgres` and it listens on `127.0.0.1:5433`, so it can run next to any other PostgreSQL on 5432. CI uses the same `postgres:18-alpine` image.

```sh
docker compose up -d --wait          # start the database and wait until it is healthy
cp .env.example .env                 # DATABASE_URL already points at 127.0.0.1:5433
cargo run -- key:generate            # set APP_KEY
cargo run -- migrate                 # create the tables
cargo run -- user:create --name "Ada" --email ada@example.com   # asks for a password
npm install
npm run dev                          # server, queue worker and Vite, at http://localhost:8000
```

The site's name in page titles and link previews comes from `APP_NAME`. If your `.env` still has `APP_NAME=Laravel`, change it to `APP_NAME=Seymour`.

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

## Licence

Seymour is licensed under the MIT License. See [LICENSE](LICENSE).

### Starter code

Seymour began from the Laravel for Rust application starter, which is also MIT-licensed, and some of that code remains. Laravel's copyright notice and licence text are kept unchanged in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
