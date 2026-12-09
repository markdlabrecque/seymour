# Halogen and larakit: ideas for Seymour's field adapter

Reviewed on 2026-12-09 against `docs/design/field-adapter.md`. The sources of both crates were read without building or running them.

**Recommendation:** borrow some ideas from halogen and almost nothing from larakit. Don't take either as a dependency. Both target `laravel-rust` 0.3, the same version as Seymour, so there is no version barrier. But each would replace Seymour's own admin rather than slot into it.

## halogen
A Filament-style admin framework, about 240k lines of Rust and 100k of TypeScript. It is MIT-licensed and first released as 0.1.0 on 2026-12-08, with 967 commits in about a week. It has around 1,400 tests, a large docs site and a frozen conformance corpus for its frontend, but it calls itself a preview. Its React app is prebuilt and embedded, and its macro generates every write path.

- **Fields:** you declare them with `TextInput::new(Product::name).required().max_length(255)` against typed `Column<M, T>` values, which are made usable by a `halogen::columns!(Model)` macro. Putting a field on a column of the wrong type fails to compile, as in Seymour's design.
- **Writes:** it reads the request as a raw `Map`, builds `Rules`, then decodes each value with `serde_json::from_value` through a `FormValue` trait. It never touches the private `Project` trait, which confirms Section 8 option E (keep away from `Valid<T>`).
- **Errors:** it collects all of them in `InvalidInput` with dot paths, using the framework's 422 response or redirect.
- **Generic limits:** `#[halogen::resource]` refuses generics. A proc macro writes one concrete impl per resource, which is the route Seymour's decision 5 turned down.
- **Schema:** typed Rust structs in `halogen-schema`, sent with camelCase keys and a version field `v`. TypeScript is generated with `ts-rs`, and a test fails when the generated file is stale. The schema is sent once and cached in the browser under a hash.
- **Widgets:** a big `switch (component.component)` in the React renderer, plus a registry for custom components that shows "Unknown component" instead of crashing.

## larakit
An admin panel for both Laravel Go and Laravel Rust, built on a shared protocol. The Rust part is about 33k lines. It is MIT-licensed, at 0.5.3, with 177 commits and 72 Rust tests.

- **Fields:** `text_input("title", "Title", |p: &Post| p.title.clone())`, so string keys plus a read closure, with nothing typed against the model's columns.
- **Validation:** you supply your own `#[laravel::input]` struct, validated with `request.validate::<In>()`. Larakit works out the field names by running that struct's `Deserialize` against a dummy that only records names.
- **Rich text:** an HTML editor whose output is cleaned with `ammonia`.
- **Errors:** a flat `Record<string, string>`, matched in the React form by `key` or `key.` prefix.

## Ideas to borrow
1. **Readable compile errors (Phase 1, §4.2):** put `#[diagnostic::on_unimplemented]` on `Field::Value` bounds and the per-field type checks, so a mistake reads like "a Boolean field can't take a column of type `String`".
2. **Required-column check (Phase 1/5, §4.3 drift test):** add to `every_content_type_matches_its_table` a check that every `Model::META` column marked required for creates is covered by a required field, `initial()`, or `SYSTEM_COLUMNS`. Halogen runs this check at startup and reports clear errors.
3. **Unique index check (§4.3/4.8):** halogen warns when a `.unique()` field has no unique index on the column alone. Seymour's drift test could check the same for `Slug::unique()`, using schema inspection.
4. **Generated TypeScript (§4.6, option F):** halogen already makes `ts-rs` work, with a test that fails when the generated file is stale. That is cheap and shown to work. Consider moving option F's switch earlier than the six-kind threshold, or at least copying the stale-file test shape for the fixture check.
5. **Schema version (§4.5):** add a version number to the schema now. It costs nothing.
6. **Two `Fields` hooks:** `normalize` can stay as it is. A later `Slug::derive_from(title)` would fill the slug from the title on create.
7. **Missing widgets (§4.6):** the registry is already checked at compile time, but at runtime it could show "Unknown field kind X" rather than throwing.
8. **Lifecycle events (Phase 4, Publishable):** halogen fires `RecordCreated`, `RecordUpdated` and `RecordDeleted` with before and after values, after the commit. That is worth copying if publishing ever needs listeners, or if revisions come back.
9. **Later, for concurrent edits:** halogen locks the row and compares `updated_at` to refuse a save made from a stale page. This isn't needed now, but note it for when multiple editors are common.

## Things to avoid
- Larakit's string keys and read closures. They lose the typed `Column` safety the design depends on.
- Larakit's sanitized HTML for rich text. Seymour's strict `RichText` JSON with server-side rendering is the stronger model.
- Halogen's do-everything resource proc macro and its embedded prebuilt app. They clash with decision 5, Seymour's own Inertia pages and the public-bundle split.
- Halogen's scale: conditions as expressions, tenancy, AI access, realtime. None of it is needed.

## How they compare with the design's framework assumptions
- **Version:** both crates target `laravel-rust` 0.3.0, the version Seymour now uses. The design's Section 2 facts have been rechecked against 0.3.0, so nothing here conflicts.
- **Spike 1 (generic handlers on the router):** halogen avoids generic handlers by generating per-resource code, and larakit registers closures with `route.get(path, move |request| ..)`. The design's Phase 1 spike has since verified that generic handlers such as `store::<Article>` register and run, so neither workaround is needed.
- **Spike 2 (awaiting a generic `UpdateBuilder`):** halogen also goes through generated per-model setters here. The Phase 1 spike verified that `UpdateBuilder` and `CreateBuilder` work generically for `M: Model`, so the design's fully generic write path holds.
- **No contradictions** to the design's facts that `#[model]` can't be generic, that `Project` is private, or about the error shape.
