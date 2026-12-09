# Laravel for Rust Application

Seymour is a headless CMS built on Laravel for Rust, served as a JSON API. It has no frontend: the `inertia` and `minijinja` framework features are disabled, so handlers return JSON (`Json(...)`, models, or `laravel::Result<T>`), never `inertia::render` or views. Skill examples that use Inertia don't apply here.

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/middleware/` — Application middleware. Add `src/http/handlers/`, organized by resource, with the first handler.
- `src/models/` — Database models and factories.
- `src/config/` — Application configuration structs.
- `src/console/` — Console commands.
- `src/events/` & `src/listeners/` — Application events and listeners.
- `database/migrations/` — SQL migrations.
- `tests/` — Feature and direct component tests (`#[laravel::test]`).

## Commands

- Run every check before you commit: `scripts/check` (format, clippy, rustdoc, tests, cargo-deny, cargo-shear). CI runs the same script as the `Check` job.
- Run tests: `cargo test` (filter by name, e.g. `cargo test posts`). Tests need PostgreSQL at `DATABASE_URL`.
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Lint Rust: `cargo clippy --all-targets -- -D warnings`
- Format Rust: `cargo fmt`
- One-time tool setup: `cargo install --locked cargo-deny@0.22.3 cargo-shear@1.14.1` (versions match CI).

## Guardrails

- The toolchain is pinned in `rust-toolchain.toml`; `rust-version` in `Cargo.toml` is the framework's MSRV. Bump either deliberately, in its own commit.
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
- `upgrading-laravel-rust` — Upgrading `laravel-rust` to the latest release and applying applicable changes from the bundled `docs/upgrade.md`.
