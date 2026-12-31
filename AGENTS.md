# Laravel for Rust Application

Seymour is a CMS built on Laravel for Rust, with an Inertia + React + TypeScript + Tailwind frontend served from `web` routes. JSON API routes live in `src/routes/api.rs`.

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/handlers/` — Request handlers organized by resource.
- `src/http/middleware/` — Application middleware (including `HandleInertiaRequests`).
- `src/models/` — Database models and factories.
- `src/config/` — Application configuration structs.
- `src/console/` — Console commands.
- `src/events/` & `src/listeners/` — Application events and listeners.
- `database/migrations/` — SQL migrations.
- `resources/js/pages/` — Inertia React page components.
- `tests/` — Feature and direct component tests (`#[laravel::test]`).

## Commands

- Run every check before you commit: `scripts/check` (Rust format, clippy, rustdoc; `npm ci`, `vp check`, `tsc`, frontend tests and build, `npm audit`; tests, cargo-deny, cargo-shear). CI runs the same script as the `Check` job.
- Start the dev database: `docker compose up -d --wait` (Seymour's own `seymour-postgres` container from `compose.yaml`, on `127.0.0.1:5433`; `.env.example`'s `DATABASE_URL` points at it). Don't use or change any other PostgreSQL on 5432; it belongs to another project. First-time setup (`.env`, `key:generate`, `migrate`, `user:create`) is in README.md.
- Run tests: `cargo test` (filter by name, e.g. `cargo test posts`). Tests need PostgreSQL at `DATABASE_URL`, running in Docker: `tests/backup.rs` dumps it through the compose container, or the one named by `SEYMOUR_DB_CONTAINER`. Each checkout gets its own test databases there (`src/testing.rs`), so worktrees can test at the same time with the same `DATABASE_URL`.
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Lint Rust: `cargo clippy --all-targets -- -D warnings`
- Format Rust: `cargo fmt`
- Typecheck frontend: `npm run types:check`
- Test frontend functions: `npm test` (`*.test.ts` beside the code, run by `vp test`)
- Lint/format frontend: `npm run check` / `npm run check:fix`
- Build frontend assets: `npm run build` (or `npm run build:ssr` for SSR)
- One-time tool setup: `cargo install --locked cargo-deny@0.22.3 cargo-shear@1.14.1` (versions match CI), and the Node version pinned in `package.json` `devEngines.runtime`.

## Guardrails

- The toolchain is pinned in `rust-toolchain.toml`; `rust-version` in `Cargo.toml` is the framework's MSRV. Bump either deliberately, in its own commit.
- Node is pinned in `package.json` `devEngines.runtime`; npm refuses any other version. Frontend lint rules (React hooks, accessibility, no `any`, warnings denied) live in `vite.config.ts`'s `lint` block and strict TypeScript in `tsconfig.json`. Don't weaken them; disable a rule only on the smallest scope, with a reason.
- Lints live in `Cargo.toml` `[lints]`. Don't weaken them globally. To relax one, use `#[expect(lint, reason = "...")]` on the smallest item that needs it; `#[allow]` is itself linted.
- Don't use `unwrap`, `expect`, `panic!`, `todo!`, `dbg!` or `println!` in application code; return `laravel::Result` and use `tracing`. In tests, prefer returning `laravel::Result<()>` with `?`; add a scoped `#[expect(...)]` only where that doesn't fit.
- `unsafe` is forbidden.
- Adding a dependency: use `cargo add`, keep `Cargo.lock` committed, and expect `scripts/check` to reject unused crates, non-crates.io sources and licences outside `deny.toml`'s allow list. Change `deny.toml` only with a stated reason.
- Updating crates: `cargo update` within the semver ranges; beyond a range, change the requirement deliberately (edit `Cargo.toml` or `cargo add <crate>@<version>`). Run `scripts/check` and land it in a pull request. No Dependabot or Renovate.

## Conventions

- Content types are defined in Rust code, not created by editors at runtime.
- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `inertia-frontend` — Building Inertia v3 + React + TypeScript pages, forms, shared props, and Vite Plus assets.
- `upgrading-laravel-rust` — Upgrading `laravel-rust` to the latest release and applying applicable changes from the bundled `docs/upgrade.md`.
