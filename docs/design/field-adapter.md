# Design: field adapter and code-declared content types

Status: approved by the owner on 2026-12-09. The owner's decisions are recorded in Section 9 and reflected throughout. No implementation code accompanies it.
Base: `main` at `d5d1fd8` (Article drafts, publishing, sign-in, local PostgreSQL). Framework: `laravel-rust` 0.3.0 (written against 0.2.0, rechecked against 0.3.0).

## 1. Problem

Article is the only content type, and it is built by hand from end to end:

| Layer | Article today |
| --- | --- |
| Storage | `#[model] struct Article` in `src/models/article.rs`, its own migration (`string` title/slug, `jsonb` body, `status`, `published_at`) |
| Validation | `StoreArticle` and `UpdateArticle` in `src/http/handlers/admin/articles.rs`: two near-identical `#[laravel::input(fills = Article)]` structs, plus `invalid!` checks in the handlers for a blank body and the slug lock |
| Input cleanup | `src/http/middleware/input.rs` trims every string except a top-level key named `body` |
| Admin UI | `ArticleForm.tsx` with hard-coded title, slug and body inputs; `Admin/Articles/{Index,Create,Edit}.tsx` |
| Public UI | `src/http/handlers/articles.rs` builds `Summary` and `bodyHtml`; `Articles/{Index,Show}.tsx` |
| Rich text | `src/support/rich_text.rs`, a strict TipTap JSON type that renders HTML in Rust, with no shared interface |

A second type such as Page would copy every row of that table. The owner has decided that content types are declared in Rust, not created by editors at runtime, and that Inertia serves both admin and public pages. This design adds a field abstraction so that a content type is a model plus a list of fields. Validation, admin forms and the admin CRUD handlers are then written once and reused.

### Goals

- Declare a content type in Rust as a `#[model]` struct plus a list of typed fields.
- Add a field type without editing the core code that runs fields.
- Write generic admin CRUD once: routes, handlers, validation, per-field errors and a schema-driven React form.
- Move Article onto it with no behaviour change, keeping the existing tests, the rich-text fixture check and the public-bundle check green.
- Use only public, documented `laravel-rust` 0.3.0 APIs.

### Non-goals (for now)

- Editors creating types or fields at runtime.
- Translations, media upload, and repeaters (a list of grouped inputs) other than the rows of an image and text that Phases 11 and 12 build. Sections 4.4 and 10 cover how media would plug in. Tags are a multi-value field that Phase 10 builds, as a linked field (4.4).
- Per-field rich-text profiles. Every rich-text field uses the one allowed set that `RichText` defines (decision 4).
- A proc macro that declares a model and its fields together (decision 5).
- Generic public templates. Public pages stay hand-written per type, because they are design work rather than CRUD.

## 2. What Laravel for Rust 0.3.0 allows and constrains

I checked these points against the 0.2.0 sources and docs in the cargo registry (`laravel-rust-*-0.2.0`), then rechecked them against 0.3.0 (`laravel-rust-*-0.3.0`). The column API, `CreateBuilder` and `UpdateBuilder` (both still `IntoFuture`), `Rules`, `InvalidInput`, `Bound`, `Model::META` and `routes()` are unchanged, and `Project` is still private. The one change is that fallbacks now handle only `GET` and `HEAD`.

| Fact | Where | Consequence |
| --- | --- | --- |
| `#[model]`, `#[factory]`, `Fill` and `#[join_row]` reject generic structs (`without_generics`). | `laravel-rust-model-macros-0.3.0/src/{model,factory,fill}.rs` | Each content type must be a concrete struct. Generic code works over `M: Model` through traits, not through generic models. |
| `#[model]` generates a typed column constant per field (`Article::title: Column<Article, String>`). `Column` exposes `name()` and `get(&model) -> &T`. | `model/column.rs` | A field definition can hold the typed column. If the field type and the column type disagree, the code does not compile, and no field names are repeated as strings. |
| `CreateBuilder<M>::set(column, value)` and `UpdateBuilder<M>::set(column, value)` are public and generic over `M: Model`. `Model::Create: From<CreateBuilder<M>> + IntoFuture`. Both builders implement `IntoFuture` for any `M: Model`. | `model/create.rs`, `model/update.rs`, `model/mod.rs` | Generic handlers can write typed values without a per-type fill struct. Verified in Phase 1 (point 2 below); both builders are `#[doc(hidden)]`. |
| `Model::META` lists the table, route key and every column, with a `required` flag for creates. | `model/mod.rs` | It supports a drift test that checks the field list against the model and the database. |
| `Rules` is a runtime builder: `field(name, [Rule..])`, `label`, `nullable`, `nested`, `each`. `Rule::custom(impl ValidationRule)`, `Rule::regex`, `Rule::max_length` and `Rule::unique_in::<T>(table, column).ignore(id)` are public. `Rules::validate(&Map<String, Value>)` runs without a request. | `laravel-rust-http-0.3.0/src/validation/mod.rs`, `rules.rs`; `laravel-rust-0.3.0/src/validation/database.rs` | Each field can contribute rules to a `Rules` value at runtime. The documented limits of request-free validation are that the errors carry no old input and that rules which read the request fail with a 500. Inertia keeps its form state on the client, so the missing old input doesn't matter. Avoid `ignore_route` and pass the loaded model's key to `ignore(id)` instead. |
| `InvalidInput::add(path, message)` and `invalid!` return the same response as failed validation. That is a redirect back with an `errors` prop for Inertia, or a `422` with `{ "message", "errors": { "path": ["..."] } }` for JSON clients. Nested paths use dots. | `docs/validation.md` "Adding errors after validation", "Validation responses" | Gives one error shape for rule failures, decode failures and content rules. |
| The typed decoding trait behind `Valid<T>` (`Project`) lives in `validation::__private`, still in 0.3.0. Only the derives implement it for app types: `db::Json`, `Enum`, `Newtype` and `#[laravel::input]`. | `validation/decoded.rs`, `database-macros/src/binding.rs` | Field value types should not plug into `Valid<T>` by hand. Generic handlers read the raw input map (`Map<String, Value>` implements `Project`, so `request.parse()` works) and decode each field with serde in our own code. |
| `#[transform(lowercase)]` only applies to `#[laravel::input]` structs. `Request::transform_input` is available to middleware. | `docs/validation.md`, `docs/requests.md` | Fields normalize their own values (slug lowercasing, trimming), and the global trim middleware has to stop hard-coding `body`. |
| `resource!(module)` registers a module of handlers and cannot take a generic instantiation. `route.get(uri, handler)` takes any handler. | `docs/routing.md` | Generic routes are registered by a small `routes::<M>(route)` helper with explicit `get`, `post` and `put` calls. |
| `#[model]` implements `RouteModel` with `PARAMETER` set to the struct name in snake case. `Bound<T: RouteModel>` is an extractor for any such `T`. | `model-macros/src/model.rs:963`, `http/src/routing/model.rs:104` | A generic handler takes `Bound<M>`, and the route URI uses `{M::PARAMETER}`. |
| Migrations are compiled in by `migrations!`, forward-only and hand-written. `make:migration` only scaffolds. Schema inspection (`columns(table)`, `has_column`) exists. | `docs/migrations.md`, `docs/schema.md` | Migrations are not generated from fields. A test checks that fields match the table instead (Section 4.3). |
| `#[model]` derives `Serialize`. Inertia `props!` accepts any `Serialize` and supports lazy and deferred props. | `docs/models.md`, `docs/inertia.md` | Field values and schema go to the page as plain JSON. Reference fields can load their options lazily. |
| Routes match by specificity, not registration order. A fixed segment beats a parameter, and a parameter beats a wildcard. | `docs/routing.md` "Route parameters"; `matchit` in `laravel-rust-http-0.3.0/src/routing/dispatch.rs` | A root `/{slug}` route would lose to `/articles`, `/login` and `/up`, but it would match every other single-segment path. |
| Files in `public/` (and built assets) are served only when no route matches, and before the fallback runs. The fallback handles only `GET` and `HEAD` (new in 0.3.0): any other method on an unknown URI gets a `404` without running the fallback or its middleware. It runs the `web` group and has no URL that `route!` can build. A parameter that fails to parse gives a `404` and does not fall through to files. | `docs/routing.md` "Fallback routes"; `routing/table.rs` (the `unmatched`, then `ServeDir`, then fallback chain); `routing/router.rs` `fallback` | A `/{slug}` route would shadow `/favicon.ico` and any later `/robots.txt`. Serving pages from the web fallback keeps static files working (4.8). |
| `Application::routes()` returns a `RouteTable`. Its `iter()` yields every route's `uri` and methods, fallbacks included (as `GET|HEAD`). `laravel route:list --json` prints the same list. | `laravel-rust-0.3.0/src/foundation/mod.rs` `routes`; `routing/table.rs` `RouteInfo` | A test can check the reserved-slug list against the registered routes (4.8). |

Phase 1 spiked the five points that were unverified, on 2026-12-09 against 0.3.0, with throwaway generic handlers registered on the real router and driven by a `#[laravel::test]`:

| # | Point | Result | What changes |
| --- | --- | --- | --- |
| 1 | A generic `async fn store<M: ..>(..)`, registered as `store::<Article>`, works on the router | **Verified, with one exception.** Generic `get`, `post` and `put` handlers instantiated as `f::<Article>` register and run. `#[laravel::auth::page(home)]` refuses a generic function at compile time: "goes on a handler: a safe async function without generic parameters". Separately, `Model` has no generic `query()`: `#[model]` generates `Article::query()` as an inherent function, and the generic one, `laravel::model::__query`, is `#[doc(hidden)]`. | Phase 3 uses the named fallback for the home page only: the type whose index is the admin home keeps one concrete wrapper, `#[laravel::auth::page(home)] pub async fn index() -> .. { entries::index::<Article>().await }`. The other handlers register generically. `ContentType` gets a one-line `fn query() -> Builder<Self> { Self::query() }` per type (or `admin_order` takes over that role), so the generic index doesn't use the hidden `__query`. |
| 2 | A generic `UpdateBuilder<M>` can be awaited in a handler | **Verified.** `UpdateBuilder::new(&mut entry).set(column, value).await` and `CreateBuilder::<M>::new().set(column, value).await` both work for `M: Model`. Both builders are reachable as `laravel::model::{CreateBuilder, UpdateBuilder}`, and `Model::Create` names `CreateBuilder` in its bounds, but both structs are marked `#[doc(hidden)]`, so they are public without being documented. | None. Phase 1 writes through them. If a later release renames them, only `src/content/fields_list.rs` changes. |
| 3 | `Bound<M>` gives the same `404` as a model argument | **Verified.** A missing key and an unparsable key (`/abc`) both give `404`, the same as `article: Article`. | None. |
| 4 | A test can build the app and read `routes()` | **Verified, with a gap.** `app.routes().iter()` works in a `#[laravel::test]`. It lists `/broadcasting/auth`, `/_workflow/resume`, `/api/{fallback}` and `/{fallback}`, but not the `.health("/up")` route, and neither does `laravel route:list`. | `reserved_slugs_cover_every_top_level_route` (4.8) can't discover `up` from the table. Keep `up` in `RESERVED` with its comment, and have the test assert it by name next to the route walk. |
| 5 | The fallback sees the path after trailing-slash trimming | **Does not hold.** Routes match `/articles/` as `/articles`, but a fallback handler's `request.path()` for `/about/` is `"/about/"`, untrimmed. | Phase 6's `page_slug` strips one trailing slash before it checks the path, so `/about/` serves the same page as `/about`. That is local to the page handler and changes nothing else in this design. |

## 3. Prior art: what to borrow

**Drupal** splits a field into three plugins. The *field type* covers storage schema, data definition and constraints. The *widget* is the form element. The *formatter* is the display. Field storage config (shared per entity type) is separate from field instance config (per bundle, with label and required). Every field gets its own table (`node__field_x`), with revisions.

- Borrow the three-way split. In this design the field type is a Rust struct that owns storage type, rules and decoding. The widget is a React component chosen by the field's `kind`. The formatter is a Rust `public_value` that runs on the server.
- Do not borrow the runtime config entities, a table per field, or config sync. Seymour's types are compiled in. A column on the type's own table keeps typed queries, unique indexes and foreign keys.

**Laravel Nova and Filament** declare fields in code on a resource class, separate from the model: `Text::make('Title')->rules('required', 'max:255')->sortable()->hideFromIndex()`. One list drives the index columns, the forms, validation and display. Filament splits the form schema from the table columns.

- Borrow fluent field builders in code, rules attached to the field, and one field list with per-field flags for index and form visibility. Nova's single list fits better than Filament's two schemas while there are only a few types.
- Do not borrow dynamic attribute access (`$model->{$attribute}`). Typed `Column<M, T>` gives the same reach with compile-time checks.

## 4. Design

### 4.1 Shape

```text
#[model] struct Article         <- storage: Rust types, DB defaults, system columns (hand-written)
impl ContentType for Article    <- labels, paths, field list, content rules (hand-written)
  fields(): Text(title), Slug(slug), RichTextField(body)
                 |
                 v
src/content/  Field trait, Fields<M>, schema, validation pipeline (core, written once)
src/content/fields/  text.rs slug.rs rich_text.rs (+ boolean, date, reference later)
src/http/handlers/admin/entries.rs  generic index/create/store/edit/update
resources/js/components/fields/     one widget per kind + typed registry
resources/js/pages/Admin/Entries/   generic Index, Create, Edit pages
```

The `#[model]` struct remains the source of truth for storage. The `ContentType` impl is the source of truth for what editors see and may change. Columns that are not in `fields()` cannot be written through the generic handlers, such as `id`, `status`, `published_at` and the timestamps. This gives the same mass-assignment protection as a fill struct.

### 4.2 The Field abstraction

There are two traits. `Field<M>` is the typed trait that field authors implement. `AnyField<M>` is the object-safe trait the core stores in a list, implemented once for every `Field<M>` by a blanket impl.

```rust
// src/content/field.rs (sketch, names provisional)
pub trait Field<M: ContentType>: Send + Sync + 'static {
    /// The model column's Rust type: `String`, `Option<Date>`, `RichText`, `u64`...
    type Value: Serialize + DeserializeOwned + Clone + Send + Sync + 'static;

    /// The widget's settings. `Config::KIND` names the widget, such as "text" or "richText".
    type Config: FieldConfig; // FieldConfig: Serialize { const KIND: &'static str; }

    fn column(&self) -> Column<M, Self::Value>;
    fn label(&self) -> &'static str;

    /// Settings the widget needs, such as `{ "maxLength": 255 }`. Never secrets or other rows.
    fn config(&self, entry: Option<&M>) -> Self::Config;

    /// The value a new entry's form starts with.
    fn initial(&self) -> serde_json::Value;

    /// Cleans the submitted value before rules run: trim, lowercase...
    fn normalize(&self, value: &mut serde_json::Value) {}

    /// Rules on the field's own path. `entry` is `Some` on update, for `unique(..).ignore(id)`.
    fn rules(&self, entry: Option<&M>) -> Vec<Rule>;

    /// Turns the submitted JSON into the column value, after the rules passed.
    fn decode(&self, value: serde_json::Value) -> Result<Self::Value, FieldError>;

    /// Checks that need the decoded value or the stored entry: blank documents, locked slugs.
    fn check(&self, value: &Self::Value, entry: Option<&M>) -> Result<(), FieldError> { Ok(()) }

    /// The value the admin form edits. Defaults to the serialized column value.
    fn admin_value(&self, value: &Self::Value) -> serde_json::Result<Value> { to_value(value) }

    /// The value a public page receives (the formatter). Rich text returns escaped HTML.
    fn public_value(&self, value: &Self::Value) -> serde_json::Value { to_value(value) }
}
```

Phase 2 put `KIND` on the config type rather than on `Field`, so a kind and the settings shape that TypeScript is generated from (4.6) can't disagree. `admin_value` returns a `Result` because serializing can fail in principle, and the handlers pass the error on.

`AnyField<M>` wraps these in object-safe methods that work on `serde_json::Value`. The important ones are `write_create(&self, CreateBuilder<M>, Value) -> CreateBuilder<M>` and `write_update(..)`, which call `builder.set(self.column(), decoded)`. Because the typed value never leaves the blanket impl, the core needs no `match` on field kinds.

Each responsibility the brief lists maps onto this trait as follows:

| Concern | Where it lives |
| --- | --- |
| Value type | `Field::Value`, which must equal the `#[model]` field type because `column()` returns `Column<M, Self::Value>` |
| Storage | The model field and the migration. One column per field, using `string`, `text`, `boolean`, `date` or `foreign_id`, and `jsonb` only for structured values such as `RichText`. There is no shared JSON blob (Section 8, option A). |
| Server validation | `rules` (framework rules, which run first), then `decode` (type and shape), then `check` (semantics). All three report at the field's name, with dot paths below it. |
| Required or optional | The column type decides. `Text::new(Article::title)` needs `Column<M, String>` and adds `Rule::required()`. `Text::optional(Page::subtitle)` needs `Column<M, Option<String>>` and marks the field nullable. A field that says required while its column is `Option`, or the reverse, does not compile. |
| Defaults | `initial()` is the starting value of the create form, such as `""`, an empty document or `false`. Database defaults stay in the migration and `#[default]`. A content type may override the starting value with `.initial(..)`. |
| Field config | Builder methods on the field struct, such as `.max_length(120)`, `.multiline()` and `.prefix("/pages/")`, read by `rules` and exposed to the widget through `config`. |
| Admin input | `KIND` and `config` go to Inertia as the schema (4.5). The React registry picks the widget by `kind`. |
| Public rendering | `public_value`, called by hand-written public handlers through a helper (4.7). |

`FieldError` is a message, `"Write something in the body."` for example, plus an optional sub-path for errors deeper in a value. The pipeline adds it to `InvalidInput` under `name` or `name.sub.path`.

### 4.3 Declaring a content type

```rust
// src/models/article.rs (Article itself is unchanged)
impl ContentType for Article {
    const LABEL: &'static str = "Article";
    const PLURAL: &'static str = "Articles";
    const ADMIN_PATH: &'static str = "articles"; // /admin/articles
    const PUBLIC_PATH: &'static str = "/articles/";

    fn fields() -> Fields<Self> {
        Fields::new()
            .add(Text::new(Self::title, "Title").max_length(255))
            .add(
                Slug::new(Self::slug, "Slug")
                    .unique()
                    .locked_when(Self::is_slug_locked)
                    .locked_message("This article has been published, so its slug can't change."),
            )
            .add(RichTextField::new(Self::body, "Body").not_blank("Write something in the body."))
    }

    fn title(&self) -> &str {
        &self.title
    }

    fn admin_order() -> impl Fn(Query<Self>) -> Query<Self> { .. } // updated_at desc, id desc
}

impl Article {
    // Phase 1 only: Phase 4 replaces this with `Publishable::was_published` (Section 6)...
    fn is_slug_locked(&self) -> bool {
        self.published_at.is_some()
    }
}
```

The `ContentType` trait sketch:

```rust
pub trait ContentType: Model + RouteModel + Serialize {
    const LABEL: &'static str;
    const PLURAL: &'static str;
    const ADMIN_PATH: &'static str;
    const PUBLIC_PATH: &'static str;
    const CREATED_MESSAGE: &'static str = "Saved.";
    const UPDATED_MESSAGE: &'static str = "Changes saved.";
    const CREATE_LABEL: &'static str = "Save"; // "Save draft" for types that publish

    fn fields() -> Fields<Self>;
    fn title(&self) -> &str;

    /// Where visitors see the entry, such as `/articles/hello` or `/about`. Admin links use it.
    fn public_url(&self) -> Option<String> { None }

    /// Rules across fields, after each field passed on its own. Most types need none.
    async fn check(input: &Decoded<Self>, entry: Option<&Self>, errors: &mut InvalidInput) -> laravel::Result<()> { Ok(()) }
}
```

**Why a trait and not a macro.** `#[model]` has to see a concrete struct with concrete field types, and its expansion is the framework's business. A `ContentType` impl next to it is ordinary Rust that rustdoc, rust-analyzer and clippy all understand. The cost is that each field name appears twice: once in the struct and once as `Self::title` in `fields()`. The second occurrence is a typed path, so the compiler catches a typo or a type mismatch. A forgotten field still compiles and becomes a column editors can't reach. Section 7 adds a test for that. The owner accepted this trade (decision 5): there will be no proc macro, so the drift test is required rather than optional.

**What stays hand-written per type:**

- The `#[model]` struct, its enums, factory and migration.
- Domain rules that are not field rules. Publishing is shared through `Publishable` (Section 6), because Article, Page and Tag use the same workflow. Each type still opts in, and its public handlers decide what visitors see. The slug lock moves into `Slug::locked_when`, which Page reuses with the same predicate.
- Public pages and their handlers, which use `public_value` helpers.
- Extra admin actions as focused sub-resources, such as `article_publication` today.

**Migrations.** Fields do not generate migrations. Migrations are forward-only and reviewed, and generating DDL from code would make a field-type change rewrite schema without anyone noticing. Instead:

1. An integration test, `every_content_type_matches_its_table`, loops over the registered types. Through the schema inspector it checks that each field's column exists and that its nullability matches whether the field is optional. It also checks that every model column is either in `fields()` or on the type's `SYSTEM_COLUMNS` list (`id`, `status`, `published_at`, timestamps). That second check catches the forgotten field.
2. Later and optional: each field exposes a `column_hint()` (`string`, `jsonb`, `foreign_id`, …), and a `content:migration Page` console command prints a migration body for a developer to paste and edit.

### 4.4 Built-in field types and how new ones plug in

Each field type is one Rust file in `src/content/fields/`, one React widget in `resources/js/components/fields/`, one line in the `kinds()` list that generates the TypeScript `FieldSchema` union (4.6) and one registry line. The validation pipeline, handlers, form and pages stay as they are.

| Field | Column type | Rules and decode | Widget (`kind`) | `public_value` |
| --- | --- | --- | --- | --- |
| `Text` | `String` / `Option<String>` | `required`, `max_length(n)`; normalize trims | `text`: `<input>`, or `<textarea>` with `.multiline()` | the string |
| `Slug` | `String` | `required`, `max_length(255)`, slug regex with today's message, `unique_in(table, column)` with `.ignore(entry.key)` on update; `.reserved(list)` adds `not_one_of(list)` for types served at the site root (4.8); normalize trims and lowercases; `check` rejects a change when `locked_when(entry)` is true; `.from(column)` names the field a new entry's slug is filled from | `slug`: prefix from `M::PUBLIC_PATH`, disabled with the locked hint when `config.locked` is true; on the New form, filled from the `config.source` field until the editor types a slug | the string |
| `RichTextField` | `RichText` (jsonb) | `required` plus `KnownMedia`, which refuses a body naming an image that isn't in the media library; `decode` uses serde into `RichText`, which already rejects any node, mark or attribute outside the allowed set; `check` applies `not_blank` | `richText`: the existing `RichTextEditor`; config `{ libraryUrl }` for body images (GH-86) | `RichText::to_html()` as a string, without images. Public handlers send `public_body_html`, which draws a body's images from the library in one query. `uses_media` finds the entries whose body names an image |
| `Boolean` (with Page) | `bool` | none, or `accepted`; with `only_one()`, a yes is refused while another entry has one, naming it | `boolean`: checkbox | the bool |
| `Date` | `civil::Date` / `Option<Date>` | `Rule::date()`; decode with serde | `date`: `<input type="date">` | ISO date; the page formats it |
| `Reference<T: ContentType>` (later) | `u64` / `Option<u64>` foreign id | `exists_in(T::META.table, "id")`, optionally filtered | `reference`: a combobox; options come from a lazy Inertia prop or a small JSON search route under `/admin/{T::ADMIN_PATH}/options` | `{ title, url }`, batch-loaded by the public handler to avoid N+1 queries |
| `Media` (later, needs its own design) | `Option<u64>` foreign id to a `media` table | `exists_in(media, id)` | `media`: pick or upload, posting to a separate `admin/media` resource with multipart | `{ url, alt, width, height }` |
| `Tags` (a linked field, Article only) | none: rows of `tags` and the `article_tag` join table | `normalize` trims, collapses inner spaces and drops blanks and repeats that differ only in case; a rule allows at most 10 tags of 50 characters; `decode` yields the tags | `tags`: chips with remove buttons, an input that adds on Enter, comma or leaving the box, and suggestions from `GET /admin/articles/tags?q=`; a tag that exists is `{ id, name }`, a typed one is its name | none: public handlers call `published_tag_names` for a whole slice with one query |
| `ImageTexts` (a linked field, Page and Article) | none: rows of `page_image_texts` or `article_image_texts`, a table per type that implements `HasImageTexts`, each with an `image_id` foreign key that is set to `null` when the media is deleted, `text` and `position` | `normalize` trims the text; a rule allows at most 30 rows; each row's image must exist and its text has at most 2000 characters; `decode` refuses unknown keys and drops rows with neither | `imageText`: the media picker beside a textarea per row, with add, remove, up and down | none: the public handlers call `public_image_texts`, which loads the rows and then their images, two queries for any number of rows |

`Reference` and `Media` show why storage stays per column. A foreign key with `constrained()` keeps the reference honest, and a JSON blob can't do that.

**Linked fields.** `Field` is bound to one column of the entry's row. A tag list has no column: it lives in other tables, so it implements `LinkedField` instead and is added with `Fields::add_linked`. The pipeline decodes it like any field, but it saves it after the row, in the same transaction (`Decoded::create` opens one only when a linked field is present; `Decoded::update` always does, Section 4.6), so an error from the link save undoes the row. `Decoded::update` also compares what each linked field loads before and after the save, and moves `updated_at` when that is all that changed, so a linked field gets this without code of its own. The edit form calls `Fields::entry`, which asks a linked field to `load` its value for the entry; `load` takes a slice of entries so a caller with many entries pays one query. Use a column field when one value fits a column and a foreign key can't help, a linked field when the value is a set of rows that other pages list or rename.

**An article's summary** is `Text::optional(Article::summary)` with at most 300 characters and `.multiline()`, listed after the slug. The list shows it under the title. It is also the article page's description; without one, the description is `RichText::excerpt` of the body, at most 160 characters.

**Which storage for a list of words.** Typed words in a `jsonb` list on the entry need no core change, but each entry keeps its own copy, so correcting a spelling means editing every entry. Tags use a shared `tags` table instead (decision 7), so one rename reaches every article and its filtered list. A repeater of grouped inputs is a different case: its rows belong to one entry and don't need renaming everywhere. Rows of plain values may stay in a `jsonb` column. Rows that point at another table, such as an image and text, get their own table, so the pointer is a foreign key that the database keeps honest (decision 8).

Rich text needs two changes on top of what exists:

- **Trimming.** `trim_strings` skips only a top-level `body` key. A rich-text field named anything else would lose the spaces between formatted runs, which `spaces_between_formatted_runs_survive_saving` guards against. Change the exemption from the key name to the value's shape, so that a top-level object whose `type` is `"doc"` is never trimmed. The `Text` and `Slug` fields also trim in `normalize`, so they don't depend on the middleware.
- **Formats.** Every rich-text field uses the one allowed set that `RichText` defines: h2, h3, lists, quote, bold, italic, strikethrough, inline code, code blocks (plain text with an optional language of letters, digits, `+`, `#` and `-`), dividers, safe links and library images (decision 4, GH-103). `RichTextField` has no format options, and its `config` carries `libraryUrl`, where the editor picks body images (GH-86), and `linkOptionsUrls`, the `entry_options` routes the link box searches to link an article or page by title (GH-105). Article and Page both have an options route, and a picked entry is stored as its public address, the same `link` mark a typed one makes. Changing the set means changing `RichText` and `extensions.ts` together, which the rich-text fixture check guards. Article and Page both render their title as the page's `h1`, so the h2/h3 limit suits both.

### 4.5 What the server sends to Inertia

Admin pages get one schema and one value map. The input shape stays flat (`{ title, slug, body }`), as today, so request payloads and the existing tests don't change.

```json
{
  "schemaVersion": 1,
  "contentType": { "label": "Article", "plural": "Articles", "adminPath": "/admin/articles", "createLabel": "Save draft", "publicPath": "/articles/" },
  "fields": [
    { "name": "title", "kind": "text", "label": "Title", "required": true, "initial": "", "config": { "maxLength": 255, "multiline": false } },
    { "name": "slug", "kind": "slug", "label": "Slug", "required": true, "initial": "",
      "config": { "maxLength": 255, "prefix": "/articles/", "locked": false,
                  "hint": "Lowercase letters, numbers and hyphens. It locks when the article is first published.",
                  "lockedHint": "Locked: this article has been published, so its address may already be shared.",
                  "source": "title" } },
    { "name": "body", "kind": "richText", "label": "Body", "required": true,
      "initial": { "type": "doc", "content": [{ "type": "paragraph" }] }, "config": {} }
  ],
  "entry": {
    "id": 7,
    "values": { "title": "…", "slug": "…", "body": { "type": "doc", "content": [] } },
    "publication": { "status": "draft", "publishedAt": null },
    "updatedAt": "2026-12-16T18:00:00.000001Z"
  }
}
```

`entry` is absent on Create, and the form starts from each field's `initial`, which each schema carries. `schemaVersion` is `SCHEMA_VERSION` in `src/content/schema.rs`; the generated TypeScript exports the same number, and the form shows a reload notice and disables saving when they differ. It goes up only when the shape of these props changes, not when a kind is added. `publication` is present only for types that publish (Section 6). Field `config` is computed per entry, which is how the slug's `locked` reaches the widget. The schema is always built on the server, so the client can't change it in a way that matters: the server validates against its own field list.

### 4.6 Generic admin CRUD

**Routes.** A helper registers the same URIs Article uses today:

```rust
// src/routes/web.rs, inside the /admin group
admin::entries::routes::<Article>(route);
admin::entries::routes::<Page>(route);
admin::entry_publication::routes::<Article>(route); // Section 6
admin::entry_publication::routes::<Page>(route);

// src/http/handlers/admin/entries.rs
pub fn routes<M: ContentType>(route: &mut Router) {
    let base = format!("/{}", M::ADMIN_PATH);
    let member = format!("{base}/{{{}}}", M::PARAMETER);

    route.get(&base, index::<M>).with_head(Head::new().title(M::PLURAL));
    route.get(&format!("{base}/create"), create::<M>).with_head(..);
    route.post(&base, store::<M>);
    route.get(&format!("{member}/edit"), edit::<M>).with_head(..);
    route.put(&member, update::<M>);
}
```

Admin URLs stay per type (decision 3): `/admin/articles` and `/admin/pages`. Each type's `ADMIN_PATH` must be distinct, and it never depends on the type's public path, so Page being served at the root doesn't affect its admin URLs.

The admin nav loops over the registered types, passed as a shared Inertia prop (`adminNav: [{ label, href }]`), so `AdminLayout` stops hard-coding Articles.

**Handlers** follow the usual resource verbs (`index`, `create`, `store`, `edit`, `update`). `destroy` arrives once deleting is a product decision. `store` and `update` share one pipeline:

1. `let mut input: Map<String, Value> = request.parse()?;` Only keys named in `fields()` are read later, so any extra keys are ignored.
2. Each field runs `normalize` on its own key.
3. Build `Rules` from every field's `rules(entry)` and `label`, then `rules.validate(&input)`. Any `Invalid` errors go into an `InvalidInput`.
4. For each field with no errors yet, run `decode` then `check`, adding any `FieldError` at `name` or `name.sub`.
5. `M::check(&decoded, entry, &mut errors)` handles rules that span fields.
6. If `errors` is not empty, return `Err(errors.into())`. The user gets every error at once. Today's handlers stop at the first `invalid!`.
7. Write through `CreateBuilder` or `UpdateBuilder` with each field's `write_*`, then `redirect!` to edit with `M::CREATED_MESSAGE` or `M::UPDATED_MESSAGE`.

The pipeline is a plain function, `Fields::<M>::validate(input, entry) -> laravel::Result<Decoded<M>>`. Handlers stay thin, and tests run it through HTTP feature tests like the ones that exist.

**Error shape.** Errors use the framework's: the `errors` prop for Inertia, and a `422` `{ message, errors: { "body": ["…"], "body.content.0": ["…"] } }` for JSON clients. Each field owns its name and any path below it. The generic form gives a field the first error whose key is `name` or starts with `name.`, which `ArticleForm` already does for `body`.

**Stale saves.** An older window must not silently undo a newer save. `entry.updatedAt` is the stored `updated_at` at full precision, the edit form sends it back as `updated_at` with each save, and `update` refuses a request without it. `Decoded::update` locks the row, compares, and writes in one transaction, so two saves from the same copy can't both pass; a mismatch is a validation failure on `updated_at`. No version column is needed. The form keeps what was typed, links to the current copy in a new tab and offers "Save mine anyway", which sends the version the refusal showed, so it is refused again if the entry has changed since.

The form holds the version it was filled from, not the latest prop: a refused save brings newer props with it. A save in the same window takes the new version. Publishing and unpublishing move `updated_at` but load nothing into the form, so the window takes that version only if the stored values are still the ones it was filled from (`version.ts`). A browser copy of unsaved writing keeps its version, so restoring an old one is refused too.

**Held edits.** A live entry can hold one edited copy of its form, in `held_edits`, that visitors don't see. It is not the history (below): saving again replaces it. `/admin/{type}/{id}/held-edit` takes the form and `updated_at` as an update does: `PUT` keeps the values after the same validation, `POST` publishes the sent values, and `DELETE` discards the copy. Drafts and scheduled entries refuse all three. Keeping writes only the `held_edits` row, so a typed tag is created on publish.

The version that every write compares is then the newer of the entry's and the copy's `updated_at` (`content::version`), and any save of the entry removes the copy, in the same transaction. The edit page sends that version as `entry.updatedAt`. It opens on the held copy, laid over the entry's values by `Fields::overlay`, with a `held` flag and a `leftOut` list. The page says the form shows edits that are not live yet, and names anything left out.

**Comparing with live.** The notice links to "Compare with live", `GET …/held-edit`, a read-only page of what publishing would change (`Fields::changes`, `Admin/Entries/Changes`). It compares the saved held copy, not unsaved typing, and says so. Each field's value on both sides goes through `initial` (for a missing value), `normalize` and the field's `shown`, and empty text, lists and objects count as none, so a change is a change in meaning, not in stored form. `shown` only reads: rich text becomes the public HTML with its images, media and rows show the image and its alt text, a related entry its title and whether it is published, and tags the tag each would link, a typed name matching an existing one ignoring case being that tag, marked when visitors don't see it. Only the changed fields are listed, in form order, "Live now" beside "After publishing", and a list that changed is shown whole. The held values are not validated, so a copy that no longer passes still shows. What was deleted since is left out with the edit page's line, a copy that changes nothing says "Publishing changes nothing.", and an entry without held edits, or one that is not live, is sent to its edit page.

**A save on a live entry.** A plain `PUT /admin/{type}/{id}` of an entry that is live when it arrives is held, not published: `update` goes through `keep` and says "Changes saved. Visitors see them once you press Publish changes." The entry's state decides, not the button, so a form opened while an entry was scheduled is held once the entry has gone live. Drafts and scheduled entries save straight away, as before. On a live entry the form has three buttons. Save holds what is on screen. Publish changes (`POST …/held-edit`) puts what is on screen live and says "Changes published.". Discard edits asks first, then sends `DELETE …/held-edit` and loads the live values into the form. Each button has its own message when the request fails, and a refusal of an older window offers to repeat that same button ("Save mine anyway", "Publish mine anyway", "Discard anyway"). The browser's copy of unsaved writing is kept per entry, so it covers all three.

Unpublishing saves the copy into the draft first, so it can be refused by a field rule, such as a tag name taken since. The publication controls then say so plainly: the held edits no longer pass a check, with the rule's message, and the editor can fix them and publish or save, or discard them, before trying again. `Fields::with_held` lays the copy over the form's values. Each field's `prune` leaves out media, tags and related entries deleted since, and `with_held` names them.

An entry has at most one held copy, and each save replaces it. The history keeps every held save as well.

**History.** Every save of an article or page keeps a version in `entry_versions` (decision 6), so nothing written is lost. A row has the entry's type and key, the signed-in user (their current name is what is shown), a `kind`, the form's `values` as `jsonb`, and `created_at`. The values are what the edit form shows right after that save, from `Fields::with_held`: every field, tags, images and rows, and for a held save the held values. A tag is kept with its name, and with its ID when it has one; a tag typed into a held save has none yet. The values name media, tags and entries without foreign keys, so a version stays intact when they are deleted.

Creating an entry, saving a draft or scheduled entry, and unpublishing an entry whose held edits go into the draft each add a `saved` version. Saving a live entry adds a `held` one. Publish changes, and publishing a draft or scheduled entry immediately, add a `published` one. Nothing else adds a version: publishing an entry that is already live (a stale tab), discarding held edits, scheduling, cancelling a schedule, unpublishing with no held edits, menu order, deleting an image, tag saves and previews. A save that changes nothing still adds one, and nothing is pruned. `content::versions::record` writes the version in the save's own transaction, so a refused or failed save keeps none; a preview's rolled-back save passes no saver. Only types with `ContentType::KEEPS_VERSIONS` keep a history, so tags have none. Entries that existed before have no history until their next save or immediate publish. If entries ever become deletable, their history goes with them.

**Restoring.** Each version, the newest included, has a Restore action in the history list and in the bar on its own page. It asks first, then `Fields::restore` saves the old form again as a new version, so history is never rewritten and a restore can itself be undone: a draft or scheduled entry is saved straight, as a `saved` version, keeping its publication state and schedule time; a live entry gets it as held edits, a `held` version that replaces any held edits, which stay in history, and visitors see it only once an editor presses Publish changes. The version is laid over the form as it is now, so a field added since keeps its current value and a removed field is ignored. Whatever it names that has been deleted since (an image, a tag, a related entry, an image in a row) is left out, and the message after restoring names it. Tags are linked by id, so a renamed or unpublished tag is linked as it is now; a tag typed into a held save is matched by name, and created on publishing or a draft save if none has that name. An entry that has ever been live keeps its current address. A never-published one gets the old address back, unless it is now taken or reserved: then it keeps its current one and the message says so. Everything else goes through today's checks: if they refuse anything, such as another page now being the front page or a required field left empty once deleted items are left out, the whole restore is refused, nothing changes, and the editor sees the field and the reason. Like every other write, it names the version of the entry its page was loaded on and is refused when the entry has changed since. Menu position is not part of the form, so a page that returns to the menu goes last. Afterwards the editor is on the edit form, with a message.

**Showing the history.** The edit form of a type with `KEEPS_VERSIONS` links to `GET /admin/{articles,pages}/{id}/versions` (`Admin/Entries/Versions`), which lists the versions newest first, 50 to a page, with when each was saved, the saver's current name and the kind: Saved, Held (not live) or Published. An entry with no versions says so.

`GET …/versions/{version}` draws one version with the same component and the same `draw` function as the public page, and is not found when the version is another entry's. Preview's save-then-roll-back can't be used here, because old values may not pass a save: the slug may be another entry's now, another page the front page, or a field added or made required since. So `Fields::past` puts the stored values into a copy of the entry in memory (`AnyField::place`), running no rule or check and writing nothing. A field the version has no value for is empty, and a value whose field has gone is ignored. Linked values go through `shown`, as in the comparison above.

Everything the public page takes from elsewhere is as it is now: the header, the publication date, image files and alt text, and the names and visibility of tags and related entries. An unpublished tag or related entry is therefore not drawn. A typed tag that no tag matches is shown by the name typed. `prune` leaves out media, tags and related entries deleted since. The `preview` prop carries `version` (`kind`, `savedBy`, `savedAt`, `historyUrl`, `leftOut`), which `SiteLayout` draws as the bar, naming what was left out; a value that no longer fits its field is left out and named too. Both addresses are for signed-in editors and send the admin's `robots: none`.

**Lost races.** A `unique` or `only_one` rule checks before the write, so another save can take the value in between and the unique index refuses the write. `Fields::store` and `Fields::save` then validate again, now that the other save has committed, and answer with the usual field message instead of a server error.

**Authorization.** Today the `Authenticate` middleware on the `/admin` group means any signed-in user can edit. That stays. A later `ContentType::policy()` hook can add per-type policies without changing the handlers.

**React side.**

```ts
// resources/js/components/fields/schema.ts: generated from Rust (see "Keeping Rust and TypeScript in step")
export type FieldSchema =
    | (FieldSchemaOf<TextConfig> & { kind: 'text' })
    | (FieldSchemaOf<SlugConfig> & { kind: 'slug' })
    | (FieldSchemaOf<RichTextConfig> & { kind: 'richText' });

// types.ts
export interface WidgetProps<K extends FieldKind> {
    schema: Extract<FieldSchema, { kind: K }>;
    value: FieldValue;         // each widget narrows its own value type
    onChange: (value: FieldValue) => void;
    onLoad: (value: FieldValue) => void; // rich text normalizes on mount
    error: string | undefined; // the first at the field's name or below it
    errors: Record<string, string | undefined>; // every one, by path, such as image_texts.1.text
}

// registry.tsx: the mapped type makes tsc fail when a kind has no widget
const widgets: { [K in FieldKind]: ComponentType<WidgetProps<K>> } = {
    text: TextWidget,
    slug: SlugWidget,
    richText: RichTextWidget,
};
```

The registry's `FieldWidget` checks the kind at runtime too. A kind the script has no widget for, such as one added by a deploy that an open page predates, renders an "Unknown field kind" notice in place of the widget instead of crashing the form; the field keeps its value and is sent back unchanged.

A linked field whose value is made of parts may add rules at paths below its name with `LinkedField::rules_below`, and its widget receives every error below the name, so each part shows its own message.

`EntryForm.tsx` replaces `ArticleForm.tsx`. It renders `fields.map(schema => widgets[schema.kind])`, and it takes over two behaviours from `ArticleForm`, applied to each field:

- After a successful `put`, the server's saved values become the new baseline for any field the user hasn't edited since sending. This covers the trimmed title and the lowercased slug.
- A widget's `onLoad` value becomes that field's default, so a freshly mounted rich-text editor doesn't mark the form dirty.

**Unsaved changes.** While the form is dirty, `useUnsavedWarning` asks before an Inertia visit, before Back and Forward, and before the browser unloads the page. A request that leaves the form on screen, such as its own save or Publish, spreads `keepsForm` into its visit options to go without asking. Inertia 3 has no cancellable event for Back and Forward, so `watchHistory`, called before `createInertiaApp`, registers a `popstate` listener ahead of Inertia's and stops the event there when the editor stays.

`Admin/Entries/{Index,Create,Edit}.tsx` replace the three Article admin pages. `Edit` shows `StatusBadge` and `PublicationControls` when `entry.publication` is present. `PublicationControls` takes its publication URL and public URL from props instead of hard-coding `/admin/articles/` and `/articles/`, and `ArticleStatus` becomes `PublicationStatus`.

**Keeping Rust and TypeScript in step.** The TypeScript schema types are generated from Rust with `ts-rs` (a dev-dependency), replacing the hand-kept union and the `field-schema-fixture.mjs` check this section first proposed; the owner chose this after the halogen review. Each kind's config struct (`TextConfig`, `SlugConfig`, `RichTextConfig`) derives `TS` in test builds. A unit test in `src/content/schema.rs` assembles `resources/js/components/fields/schema.ts` from them, plus the shared `FieldSchemaOf<C>`, the `Entry` props and `FIELD_SCHEMA_VERSION`, and fails when the committed file differs; `UPDATE_FIELD_SCHEMA=1 cargo test --lib content::schema` rewrites it. A second test fails when a content type uses a kind missing from the generator's `kinds()` list. `scripts/check` runs these tests before `vp check` and `tsc`, so the chain is: a Rust field's kind must be generated, and every generated kind must have a widget. The generated file is left out of `vp fmt`, but not out of lint.

**Bundle split.** Only admin pages import `EntryForm` and the registry, so TipTap stays out of public pages. `scripts/public-bundle-check.mjs` keeps its list, and each new public page joins it in the same PR that adds the page.

### 4.7 Public rendering

Public handlers stay per type. They call a helper:

```rust
let props = Article::fields().public_values(&article); // { title, slug, body: "<p>…</p>" }
```

Article's public props do not change in this plan, which keeps `bodyHtml` and the current `Articles/Show` props exactly as they are. Page's public handler uses the helper from the start. Moving Article to the helper later would be a separate, small PR that renames a prop.

### 4.8 Pages at the site root

Decision 1 serves pages at `/{slug}`, so `/about` is a page. Pages then share their address space with every top-level route and every file in `public/`. The design has to handle four things.

**Serve pages from the web fallback, not a `/{slug}` route.** Routes match by specificity, so a `/{slug}` route would correctly lose to `/articles`, `/login` and `/up`. It would also take every other single-segment path, though, and the framework serves `public/` files only when no route matches, so `/favicon.ico` would reach the page handler and get a 404. The request order is: routes, then `public/` files and built assets, then the fallback. Making the page handler the web fallback means a route always beats a page, and so does a file:

```rust
// src/routes/web.rs: replaces the `abort(404)` fallback and stays the last line
route.fallback(pages::show);

// src/http/handlers/pages.rs (sketch)
pub async fn show(request: Request) -> laravel::Result<inertia::Page> {
    // 404 unless the path is one slug-shaped segment...
    let slug = page_slug(&request)?;
    let page = Page::published().filter(Page::slug.eq(slug)).first_or_fail().await?;

    head::merge(&page);
    Ok(inertia::render("Pages/Show", Page::fields().public_values(&page)))
}
```

What comes with the fallback:

- It handles only GET and HEAD. The framework answers any other method on an unknown path with a 404 before the fallback or its middleware runs, so the handler needs no method check.
- It has no URL that `route!` can build. A page's address comes from `Page::public_url()` (`format!("/{slug}")`), which the admin "View public page" link and any later navigation use.
- A path containing a dot or more than one segment 404s without a query. A slug-shaped path that matches no published page costs one indexed query, then 404s through the Inertia `Error` page as it does today.
- `/` is `home::show`, a route: it shows the published page ticked "Use as front page", if there is one, then the five newest published articles. That page is left out of the header's links, keeps its `/{slug}` address and names `/` as its canonical link there. `Boolean::only_one` and a partial unique index on `pages.is_front_page` keep it to one page.
- `/api/...` is still handled by the API group's own fallback, because the longest matching prefix wins.
- The model's name clashes with `laravel::inertia::Page`, which the handlers already import as `Page`. Keep the model as `Page`, and write the Inertia type as `inertia::Page` in any handler that uses both.

**Reserved slugs.** A page whose slug matches a top-level route or a `public/` entry could be saved but never shown. Page's slug field rejects those names:

```rust
Slug::new(Self::slug, "Slug")
    .unique()
    .reserved(crate::routes::web::RESERVED)
    .locked_when(Self::was_published)
```

`RESERVED` lives in `src/routes/web.rs` next to the routes it mirrors, so whoever adds a top-level route sees it:

| Reserved | Why |
| --- | --- |
| `admin` | The admin group and the `/admin` redirect |
| `login`, `logout` | Sessions |
| `articles` | Article index and show |
| `search` | The visitors' search page |
| `preview` | Shared preview links under `/preview/` (section 6, Preview) |
| `up` | Health check (`.health("/up")` in `src/app.rs`) |
| `api` | API routes and the API fallback |
| `broadcasting` | `POST /broadcasting/auth`, registered by `.channels(..)` |
| `build`, `hot` | Vite's `public/build` directory and its `public/hot` dev marker (both gitignored) |
| `storage` | Kept free for a public-disk link |

Names with a dot, such as `favicon.ico`, `robots.txt` and `sitemap.xml`, can never be slugs, because the slug regex allows only lowercase letters, digits and single hyphens. The rule is `Rule::not_one_of(RESERVED)` with the message "This address is used by the site. Choose another." `normalize` lowercases the slug before the rules run, so `Admin` is rejected too. Article doesn't use `.reserved`, because its slugs always sit under `/articles/`.

**Uniqueness.** A unique index on `pages.slug` plus `unique_in("pages", "slug")` keeps page slugs unique within the table, the same way Article's are. Pages and articles can't collide, because every article URL starts with `/articles/` and `articles` is reserved. If a second type is ever served at the root, uniqueness would have to span both tables through a custom rule that checks both. Nothing needs that now.

**Keeping the list in step.** An integration test, `reserved_slugs_cover_every_top_level_route`, checks three things:

1. It builds the app and walks `routes().iter()`. For every route whose first URI segment is fixed (not `{..}`) and not empty, it asserts that segment is in `RESERVED`. That covers routes the framework or a package registers, such as `/up` and `/broadcasting/auth`.
2. It lists the top-level entries in `public/`, adds `build` and `hot` because they are gitignored and may be missing in CI, and asserts that every slug-shaped name is in `RESERVED`.
3. It asserts that every `RESERVED` entry is slug-shaped, so the list holds no entries the regex already excludes.

An entry with no matching route, such as `storage`, is allowed. The test only fails when a route or file is missing from the list.

**Pages already using a newly reserved name.** The test keeps the code and the list in step, but it can't see the database. A newly reserved name would silently hide a published page that has it. So the PR that reserves a new name also adds a migration that fails when any page already uses that slug, naming the page, as `reserve_search_address` does for `search` and `reserve_preview_address` for `preview`. Published slugs are locked in the admin, so its message gives the statement that changes one.

## 5. Adding a field type: worked example (Boolean, with Page)

1. `src/content/fields/boolean.rs`: `pub struct Boolean<M> { column: Column<M, bool>, label, initial: bool }`, `impl Field<M> for Boolean<M>` with `KIND = "boolean"`, no rules, and `decode` through serde.
2. `resources/js/components/fields/BooleanWidget.tsx`: a labelled checkbox with error text.
3. Add `BooleanConfig` to `kinds()` in `src/content/schema.rs`, regenerate `schema.ts`, and add one registry line.
4. Use it: `.add(Boolean::new(Self::show_in_nav, "Show in navigation"))`.

Nothing in `src/content/{field,fields_list,pipeline}.rs`, `entries.rs`, `EntryForm.tsx` or the generic pages changes. Phase 5 checks exactly that with `git diff --stat`.

**The exception: linked fields.** A field with no column of its own (`Tags`, Phase 10) can't be written with the entry's row, so it needed the core to learn a second kind of field: `field.rs` (`LinkedField`, `LinkedWrite`, `Decoding`), `fields_list.rs` (`add_linked`), `pipeline.rs` (links saved after the row in the row's transaction) and `schema.rs` plus `entries.rs` (the edit form loads linked values before it draws). That is a one-off cost. A second linked field, such as categories, adds a field file and a widget and changes none of those files. Column fields still change none of them.

The rows of an image and text (`ImageTexts`, Phase 11) are a stated exception to that. They needed two hooks on linked fields, both empty by default: `rules_below` (rules at paths below the name) and `uses_media` (the entries that use a media file, which `media_entries.rs` adds to its list). `EntryForm.tsx` also passes each widget every error below its name. Giving Article the same rows (Phase 12) changed none of those files.

## 6. Publishing

Page uses Article's draft and publish workflow (decision 2). Publishing is therefore generalized in Phase 4, the PR immediately before Page, using Article alone. Article's existing publication tests prove the extraction before Page depends on it.

```rust
// src/content/publication.rs (sketch)
pub trait Publishable: ContentType {
    fn status_column() -> Column<Self, Status>;
    fn published_at_column() -> Column<Self, Option<Timestamp>>;

    fn is_published(&self) -> bool {
        *Self::status_column().get(self) == Status::Published && !self.goes_live_later()
    }

    /// Unpublishing keeps `published_at`, so a once-published entry keeps its slug locked.
    fn was_published(&self) -> bool {
        Self::published_at_column().get(self).is_some() && !self.goes_live_later()
    }

    fn published() -> Query<Self> {
        let published_at = Self::published_at_column();
        Self::query()
            .filter(Self::status_column().eq(Status::Published))
            .filter(published_at.is_null() | published_at.le(Some(laravel::now().timestamp())))
    }
}
```

- `admin::entry_publication::{routes, store, destroy}::<M: Publishable>` replaces `article_publication`. `store` sets `Published` and sets `published_at` only when it is empty. `destroy` sets `Draft` and keeps `published_at`, except for a scheduled entry, which was never live: its `published_at` is cleared. It writes through `UpdateBuilder::set`, which Phase 1 verified (point 2 in Section 2). The `POST` and `DELETE {member}/publication` URIs stay the same.
- Flash messages come from `M::LABEL`, such as `"{label} published."` and `"{label} unpublished. Its address stays reserved."`, so Article's wording doesn't change. A type that sets `RESERVES_ADDRESS` to `false`, as Tag does, gets the message without its second sentence. The slug widget's hints use the lowercase label in the same way ("It locks when the page is first published.").
- `Status` moves from `src/models/article.rs` to `src/content/publication.rs`. `crate::models` re-exports it, so `app::models::Status` keeps working in tests. Page stores it in the same kind of `status` text column, with a default of `draft`. Tag's column defaults to `published` (see below).
- `ContentType::publication(&self) -> Option<Publication>` defaults to `None`. Without specialization there is no blanket impl, so each `Publishable` type overrides it in one line, and the generic Edit page reads `entry.publication` from it.
- Scheduling is `status` `published` with a `published_at` in the future, so there is no extra column or job. Every public read must use `published()`. `store` takes an optional `publish_at`, which must be in the future. It is allowed only for types with `SCHEDULABLE` (Article and Page) and only for entries that have never been live, since a new time would overwrite the first-published one and unlock the slug. `Publication.status` is `draft`, `scheduled` or `published`.
- Both types lock their slug with `Slug::locked_when(Self::was_published)`. Article's `is_slug_locked` from Phase 1 is removed.

**Preview.** `GET /admin/{articles,pages}/{id}/preview` shows a signed-in editor the saved entry as visitors would see it, published or not. Each type's public handler and its preview share one `render` function and page component. The preview adds a `preview` prop, which `SiteLayout` draws as a bar, and the public header's `siteNav`, which admin addresses otherwise don't get. `ContentType::preview_url` (default `None`) gives the edit form its link.

**Shared preview links.** Beside Preview, "Copy preview link" posts to `/admin/{articles,pages}/{id}/preview-link`, which answers `{ "url": ... }`. The `preview_links` table keeps one row per draft or held copy: `entry_type` and `entry_id` as in `held_edits`, `held_edit_id` (null for a draft; no foreign key, so the row outlives a published copy) and a random 40-character `token`, unique. Copying again for the same draft or held copy returns the same row; a live entry without held edits is refused. `GET /preview/{token}` needs no sign-in and draws the same preview with the latest saved content, not a snapshot. It redirects to the entry's public page once what it previews is live: a draft link when the entry is live (a scheduled entry counts as a draft until its time), a held link when the entry's held copy is no longer that row. It is not found for an unknown token, a missing entry, a held link on an entry that isn't live, or content that no longer passes validation. Discarding held edits deletes their links, and a real unpublish deletes all of the entry's links, so a link never shows a later draft or held copy; cancelling a schedule and ordinary saves keep them (`keep` updates the held row in place). The `preview` prop is `{ shared: true, held? }`, with `editUrl` only for a signed-in editor, and the bar tells guests that anyone with the link can see the page; nothing on it names an admin address. The route sends `robots: none`; `robots.txt` doesn't block it, so search engines can read the noindex.

## 7. Moving Article across without regressions

Article's table, model, factory, URLs and request payloads do not change. The work replaces the code that handles them. What protects each behaviour:

| Behaviour | Protected by |
| --- | --- |
| Guests redirected or given 401 | `guests_cannot_reach_the_article_admin` (unchanged). Generic routes sit in the same `Authenticate` group. |
| Draft saved, slug lowercased, body stored | `editors_can_save_a_draft` (unchanged) |
| Spaces between formatted runs kept; title and slug trimmed | `spaces_between_formatted_runs_survive_saving` (unchanged). Depends on the trim exemption keyed on shape (4.4). |
| Disallowed body content rejected at `body` | `a_body_the_types_do_not_allow_is_rejected` (unchanged): `decode` errors land at `body` |
| Blank body message | `a_blank_body_is_rejected` (unchanged): `not_blank("Write something in the body.")` |
| Slug format and uniqueness | `slugs_must_be_well_formed_and_unique` and `an_update_cannot_take_another_articles_slug` (unchanged) |
| Update keeps its own slug | `editors_can_update_a_draft_keeping_its_own_slug`: the `PUT` part is unchanged (`unique().ignore(entry.id)`) |
| Slug lock after publishing, including after unpublishing | `the_slug_locks_once_published` and `a_never_published_draft_can_change_its_slug` (unchanged): `Slug::locked_when` with the same message |
| Publish, unpublish, public pages | `tests/article_publication.rs` and `tests/articles.rs` (unchanged in every phase, including the `Publishable` extraction in Phase 4) |
| Editor and Rust types agree | `rich-text-fixture.mjs --check` and `it_round_trips_what_the_editor_saves` (unchanged; `RichText` and `extensions.ts` are untouched) |
| No editor code on public pages | `public-bundle-check.mjs` (unchanged list) |

Test edits that the change requires, listed so a reviewer can check that nothing else moved:

- `tests/admin_articles.rs`:
  - `.component("Admin/Articles/Index" | "Create" | "Edit")` becomes `"Admin/Entries/…"` (3 assertions).
  - `.has_count("articles", 2)` becomes `.has_count("entries", 2)`.
  - `.equals("article.slug", "mine")` becomes `.equals("entry.values.slug", "mine")`.
- New: one test that the Edit page's `fields` prop lists `title`, `slug` and `body` with their kinds, and that `slug`'s `config.locked` is true for a published article.
- New: `every_content_type_matches_its_table` (4.3).
- New unit tests, with no database, in `src/content/fields/*.rs` for `normalize`, `decode` and `check`. Examples: the slug trims and lowercases, a locked slug rejects a change, a blank rich-text document fails `not_blank`, and a `Text` max length appears in `config`.

UI checks that need a browser, run by hand on a dev server before each UI PR merges:

- Create shows empty fields.
- Errors appear under the right field, with `aria-invalid` and `aria-describedby` set.
- A freshly loaded rich-text editor is not marked dirty.
- The trimmed title and lowercased slug come back as the new baseline.
- The slug is disabled with the locked hint once published.
- The publication controls still work with unsaved edits.

The writing-tests rules mean a new end-to-end test is only worth it for the editing journey. Whether to add one is left to the owner, not built into the plan.

## 8. Alternatives considered

| Option | For | Against | Verdict |
| --- | --- | --- | --- |
| A. One `entries` table with a `type` column and a jsonb `fields` blob (Statamic and postmeta style) | No migration per type, and new fields are free | Loses typed columns, typed queries, real unique indexes (slug uniqueness per type would need expression indexes) and foreign keys for references. Runtime flexibility is not needed, because types are compiled in. | Rejected |
| B. A proc-macro `#[content_type]` that generates the model, fields and fill structs from one annotated struct | No duplication | Needs a proc-macro crate and a workspace. It depends on how `#[model]` expands, it is harder to debug, and it adds compile time. | Rejected (decision 5) |
| C. A `macro_rules! content_type!` that emits the struct and the `fields()` | Less duplication, no new crate | Hides the struct from rust-analyzer and rustdoc, and still emits `#[model]` attributes indirectly | Rejected, like B |
| D. Keep handlers per type and extract only shared widgets and validation helpers, as a library rather than a framework | The least abstraction | Every type still copies index, create, store, edit and update, two request structs and a page per action | The fallback if the Page step (Phase 5) shows the generic layer isn't paying for itself |
| E. Generic `#[laravel::input]` structs (`EntryInput<M>`) through `Valid<T>` and `ValidatesRequest::rules` | Reuses `Valid<T>` and keeps old input | The struct would still need a typed field per column. Hand-implementing `Validate` touches the private `Project` trait. | Rejected. The plan reads the raw map plus `Rules` and decodes with serde. |
| F. Generate TypeScript types from Rust (`ts-rs`, `specta`) | No hand-kept TypeScript union | Adds a dependency and a build step | Adopted in Phase 2 with `ts-rs`, as a dev-dependency checked by a unit test (4.6) |
| G. A server-driven form for every type, with no override | Simplest | Some types will want a custom layout | Generic pages by default. A type may set `const ADMIN_COMPONENT` to its own page that reuses `EntryForm`. |
| H. Serve root pages from a `/{slug}` route | An ordinary route that `route!` can link to | It matches every single-segment path, which shadows `public/` files such as `/favicon.ico`, and registration order doesn't change that | Rejected in favour of the web fallback (4.8) |
| I. One generic admin URL scheme, `/admin/entries/{type}` | One set of routes | Changes today's URLs and turns the type into a runtime string | Rejected (decision 3) |
| J. Per-field rich-text profiles, such as a summary without headings | Tighter content per field | A `check` per profile plus toolbar config, for no current need | Rejected for now (decision 4) |

## 9. Owner decisions

| # | Question | Decision | Where it shows up |
| --- | --- | --- | --- |
| 1 | Where are pages served? | At the site root, `/{slug}` | 4.8, Phases 5 and 6 |
| 2 | Does Page publish? | Yes, with Article's draft and publish workflow | Section 6, Phase 4 |
| 3 | Admin URLs | Per type: `/admin/articles`, `/admin/pages` | 4.6 |
| 4 | Rich-text profiles | One shared allowed set, with no per-field narrowing | 4.4, Section 8 (J) |
| 5 | Field names in both the `#[model]` struct and `fields()` | Accepted, with no proc macro | 4.3, Section 8 (B, C) |
| 6 | Revisions and edit history | Every save of an article or page keeps a version in one shared `entry_versions` table. Editors can list and view them (#149), and restore any of them as a new version (#139). | 4.6 (History) |
| 7 | Where does a tag live? | A separate Tags list: a `tags` table with its own admin screen at `/admin/tags` and an `article_tag` join table. Renaming a tag once changes it on every article. Typed words in a `jsonb` list were the smaller alternative and were not chosen. | 4.4, Section 5, Phase 10 |
| 8 | What do the first repeating rows hold? | An image and plain text, on pages, and then on articles. Each row is in a table of its own, so deleting media clears the image from it. A configurable repeater was not chosen. | 4.4, Section 5, Phases 11 and 12 |

No questions are open. Decision 6 changed after Reference and Media landed: versions share one snapshot table, `entry_versions`, rather than a table per type.

## 10. Phased build plan

Each phase is one PR off `main`. `scripts/check` passes before every merge.

| # | PR | Scope | How it's verified |
| --- | --- | --- | --- |
| 0 | This document | Design and owner decisions on Section 9 | Review |
| 1 | Field core behind Article's existing handlers | Spike the unverified points in Section 2 first. Add `src/content/` (`Field`, `AnyField`, `Fields`, the pipeline, `ContentType`), the `Text`, `Slug` and `RichTextField` fields, and `impl ContentType for Article`. Rewrite `admin::articles::{store, update}` to call `Fields::<Article>::validate` and write through the builders, then delete `StoreArticle` and `UpdateArticle`. Change the trim middleware exemption to key on shape. Pages and routes don't change. | Every existing test passes without edits. New unit tests for field `normalize`, `decode` and `check`. This proves validation and the write path end to end with no UI change. |
| 2 | Schema-driven form | The `fields` and `entry` props on Article Create and Edit. `EntryForm` plus the `text`, `slug` and `richText` widgets and the typed registry. The Article pages render `EntryForm`. TypeScript schema types generated with `ts-rs`, checked in `scripts/check`, plus `schemaVersion` and the unknown-kind fallback (4.5, 4.6). | `tsc`, `vp check`, the public-bundle check, a new props test, and the manual browser checklist (Section 7) |
| 3 | Generic handlers and pages | `admin::entries::{routes, index, create, store, edit, update}::<M>`, `Admin/Entries/*` pages and the admin nav from shared props. Delete `admin/articles.rs`, `ArticleForm.tsx` and `Admin/Articles/*`. | The 5 listed test edits only. `laravel route:list` shows the same methods and URIs as before. Manual checklist again. |
| 4 | `Publishable`, on Article alone | Move `Status` to `src/content/publication.rs` (re-exported). Add the `Publishable` trait, the `publication` hook and the generic `entry_publication` sub-resource and routes. `PublicationControls` and `StatusBadge` take URLs and labels from props. Delete `article_publication.rs`. | `tests/article_publication.rs` and the slug-lock tests pass without edits. `laravel route:list` shows the same publication URIs. Manual check that publish and unpublish still work with unsaved edits. |
| 5 | Page type and admin, the proving step | Page model, migration (unique `slug`, `status` defaulting to `draft`, `published_at`), factory with `published()`, `impl ContentType + Publishable` (title, slug, body, plus `show_in_nav` with the new `Boolean` field). Add `RESERVED` and `Slug::reserved`. Register Page's admin and publication routes, and add Page to the admin nav. No public page yet. | Page feature tests: admin CRUD at `/admin/pages`, the publish, unpublish and slug-lock cases from `article_publication.rs` run for Page, a boolean saves, and `admin` and `Login` are rejected as slugs. `reserved_slugs_cover_every_top_level_route` and `every_content_type_matches_its_table` cover Page. `git diff --stat main` shows no changes to the core files listed in Section 5, apart from the `Boolean` field and widget and the `reserved` option on `Slug`. That is the evidence the abstraction holds. |
| 6 | Pages at the site root | `pages::show` becomes the web fallback (4.8), plus `Pages/Show.tsx`, page head metadata, `Page::public_url` for the admin "View public page" link, and `Pages/Show.tsx` on the public-bundle list. | Feature tests: a published `/about` renders, a draft and an unknown slug 404, `/articles`, `/login` and `/up` still reach their routes, and `/favicon.ico` is still served from `public/`. The public-bundle check passes. |
| 7 | `Date` | The field and widget | Unit tests and one feature test on whichever type gets a date |
| 8 | `Reference<T>` | The field, the combobox widget, the lazy options prop or search route, and batch loading for public pages | Feature tests for `exists` validation and the options endpoint; a query-count check on the public page |
| 9 | Media | A separate design first: storage disk, upload resource, image sizes | Its own plan |
| 10 | Tags | A `Tag` content type (`name`, unique ignoring case) with admin at `/admin/tags`; the `article_tag` join table with `position` and cascading foreign keys; linked fields in the core (4.4, Section 5); the `Tags` field and widget; `GET /admin/articles/tags?q=` for signed-in editors; `/articles?tag=` for published articles; tags linked on the article page; demo content. Out of scope: deleting or merging tags, tags on pages. | `tests/article_tags.rs`: tags save, change and clear; the limits are refused at the field; a rename reaches every article and its filtered list; a failed link save leaves the article unchanged; tags for three articles load in one query; drafts are never listed; guests can't read suggestions. The generated types and `scripts/check` pass. |
| 11 | Rows of images and text on pages | The `page_image_texts` table; the `ImageTexts` linked field and widget; the two linked-field hooks and the form change (Section 5); the rows under the page body; demo content. Out of scope: rows on articles, a configurable repeater, formatted text, captions, image side or size, dragging. | `tests/page_image_texts.rs`: rows save, reorder and clear; deleting media keeps each row's text; a delete during a save refuses it; bad cells report in every row; a rows-only save moves `updated_at`; thirty rows take two queries. A browser check by keyboard and at desktop and phone widths. |
| 12 | Rows of images and text on articles | The `article_image_texts` table; `ImageTexts` made to serve any type that implements `HasImageTexts`; the rows under the article body, before the related article; demo content. The article's own image is unchanged. Out of scope: the same as Phase 11, and changes to rows on pages. | `tests/article_image_texts.rs`: rows save, reorder, clear and show, and a rows-only save moves `updated_at`; deleting media keeps each row's text and names the article once; a delete during a save refuses it; thirty rows take two queries. A browser check by keyboard and at desktop and phone widths. |

### What Phase 3 built differently

- **The admin home.** `entries::routes::<M>(route, index)` takes the index handler. Article passes `admin::home`, the concrete `#[laravel::auth::page(home)]` wrapper from Section 2 point 1; other types pass `entries::index::<M>`. The same wrapper is the default target of `Redirect::intended` after sign-in.
- **Part of Phase 4 came forward.** The generic Edit page can't name Article, so Phase 3 added `ContentType::publication()` (default `None`, Article overrides it), the `Publication` props type, `ContentType::public_url()`, and `PublicationControls` and `StatusBadge` taking their URL and status from props (`ArticleStatus` became the generated `PublicationStatus`). Phase 4 still adds `Publishable`, moves `Status` and replaces `article_publication` with the generic sub-resource.
- **`ContentType` grew** `LABEL`, `PLURAL`, `ADMIN_PATH`, `CREATED_MESSAGE` and `UPDATED_MESSAGE` as in 4.3, plus `admin_index()` (the index query and its order, in place of `query()` or `admin_order`), `title()` and `updated_at()` for the index rows. `PUBLIC_PATH` wasn't needed: `public_url()` and the slug's `prefix` cover it.
- **Props.** Admin pages get a `contentType` prop (`label`, `plural`, `adminPath`, `createLabel`), and `entry` carries `publicUrl` and `publication`. `adminNav` is shared only with signed-in users. The additions are optional fields, so `SCHEMA_VERSION` stays 1.
- **One more test edit** than Section 7 lists: `tests/sessions.rs` asserted the `Admin/Articles/Index` component.

### What Phase 4 built differently

- **`ContentType` gained a required `query()`**, the base query that `Publishable::published()` builds on. `admin_index()` now defaults to it, so the drift test's fixture type in `tests/content_types.rs` renames its `admin_index` to `query` (a one-line edit). Article overrides both.
- **`Publication` moved too.** The props type now lives in `src/content/publication.rs` beside `Status` and `Publishable`. `crate::models::Status` stays as a re-export, so the Article tests didn't change.
- **Flash messages come from `LABEL`** ("Article published.", "Article unpublished. Its address stays reserved."). The slug hints are still written out in Article's `Slug` builder, not derived from `LABEL`.
- **The public article pages still filter on `Article::status` directly.** `Publishable::published()` has only its own test until Page's public page (Phase 6) uses it.

### What Phase 5 built differently

- **Page needed no core changes.** None of the files Section 5 lists changed. The additions are the `Boolean` field and widget, `Slug::reserved`, and Page's own model, migration and routes.
- **The route walk skips names that can't be slugs.** The framework registers `/_workflow/resume`, so `reserved_slugs_cover_every_top_level_route` checks only slug-shaped first segments. Its third check, that every `RESERVED` entry is slug-shaped, is a test of its own.
- **`show_in_nav` is a `#[default]` column**, so factories and `create!` can leave it out. `Boolean` has no `.initial(..)`: it starts as `false`.
- **One existing test changed.** `tests/sessions.rs` lists the whole admin nav, which now includes Pages.

If Phase 5 shows that Page needed core changes beyond a new field or field option, stop and reassess. Either fix the seam, or fall back to option D before adding more field types.

### What Phase 6 built differently

- **`public_value` returns a `Result`**, as `admin_value` does, and so does `Fields::public_values`.
- **`public_values` includes every field.** Page's props carry `show_in_nav`, which `Pages/Show` ignores. A type with a field visitors shouldn't see can't use the helper as it is.
- **Article's public handlers query `Article::published()`.** Their props don't change.
- **The slug message's example is a `Slug::example(..)` option.** Without it the message names no example.

### What Phase 7 built differently

- **The article page changed.** Article's `updated_on` is its first optional date, so `articles::show` sends an `updatedOn` prop beside `bodyHtml` (4.7 expected no change to this handler). The index doesn't send it.
- **An emptied date** reaches the server as `null` from the widget, or `""` from other clients. `Date::optional` stores both as no date.

### What Phase 8 built differently

- **The first reference is an article's related article.** The field is `Reference<M, T>` on `Option<u64>`; there is no required form yet. Its rule is `Rule::exists_in` on the target's key, and `check` rejects the entry itself.
- **Targets implement `Referenceable`**, a `ContentType` with a `u64` key. Its `title_column()`, on `ContentType` itself, is the column editors search, both here and in the admin lists. A type that sets `SEARCHES_TEXT` also has its text searched in its admin list (`src/content/search.rs`). Its options route, `admin::entry_options::routes::<T>`, is registered per target type.
- **The options route also takes `?id=`**, because the form stores only an id and the widget needs that entry's title. It lists drafts, returns at most 20 matches by title, and `ReferenceConfig` carries `excludedId` so an entry isn't offered to itself.
- **Public links come from `published_targets`, not `public_value`.** It takes a slice of entries and runs one query. It requires a `Publishable` target, and `Reference::public_value` is `null`, so `public_values` never names a draft.

### What Phase 10 built differently

- **The core changed in more files than the plan named.** Besides `field.rs`, `pipeline.rs` and `entries.rs`, `fields_list.rs` gained `add_linked` and `schema.rs` made `Fields::entry` async so it can load linked values. Every column field is now wrapped in `Columned` when added, because one blanket `impl AnyField for F: Field` can't sit beside the linked one.
- **`Decoded::create` and `Decoded::update` now run the write.** They returned a builder to await. They opened a transaction only when the type had a linked field; `update` now always opens one (Section 4.6).
- **The tag list is limited and cleaned in the field**, not in the widget alone: `normalize` collapses spaces and drops blanks and case-only repeats, and one rule refuses more than 10 tags, a tag over 50 characters or a value that isn't a list of text.
- **Saving matches names to tags ignoring capitals.** A name that differs from an existing tag only in capitals links that tag and keeps its spelling. The unique index is on `lower(name)`, which the schema builder can't express, so the migration adds it with one raw statement. `Text::unique_ignoring_case` is the matching rule, and it ignores the entry being edited.
- **A tag that exists is saved by its id.** The edit form and the suggestions hold `{ id, name }`, so a form opened before a rename links the same tag and then shows its new name. Saving by name alone would bring the old tag back, and the stale-save check can't catch it: a rename doesn't change the article, so it leaves `updated_at`, the feed and the admin list as they are. Only a name the editor typed is matched by name.
- **A tag with no articles stays.** Clearing an article's tags removes links only; Tags has no delete yet.
- **`/articles?tag=` compares ignoring capitals**, so a link survives a rename of capitals only. A rename to another word changes the address, and the old address lists nothing.
- **Public handlers load tags with `published_tag_names`**, one query for any number of articles, and `Fields::public_values` shows `null` for a linked field, as it does for a reference.

### Unpublishing tags

- **A tag starts published.** `Tag` implements `Publishable`, but it has no draft step: the `status` column defaults to `published` and `published_at` to the current time, so the Tags screen and an article's tag box need no code for it. The migration dates the tags that already existed from their `created_at`. A tag can't be scheduled, so its public reads filter on `status` alone.
- **Unpublishing hides a tag from visitors and keeps its links.** Article pages load tags with `published_tag_names`, and `/articles?tag=` lists nothing for an unpublished tag, as for an unknown one. The articles themselves stay published.
- **The article form shows every tag**, through `stored_tags`, because saving writes back what the form holds. Suggestions leave unpublished tags out. Typing the name of one links it and leaves it unpublished.

### What Phase 11 built differently

- **Blank rows are dropped in `decode`, not in `normalize`.** Dropping them before the rules ran would renumber the rows, and an error would show on the wrong one in the editor. So a blank row counts toward the limit of 30.
- **The media widget was split.** `MediaWidget.tsx` exports `useMediaLibrary` and `ImagePicker`, so that all the rows share one read of the library.

### What Phase 12 built differently

- **One field serves both types.** A type implements `HasImageTexts` and its row model `ImageTextRow`, so the field, the public query and the public component (`ImageTextRows.tsx`) are written once. Each type keeps a table of its own, with a real foreign key to its entry.
- **The editor's limit message names the type**, from a new `holder` setting of the widget.

**Phase 2 notes.** Where the build differs from the sections above, and what the later phases pick up:

- Article's Edit page keeps its `article` prop next to `fields` and `entry`, for `StatusBadge`, `PublicationControls` and the unchanged `equals("article.slug", ..)` assertion. Phase 3 drops it with the listed test edit, and Phase 4 replaces it with `entry.publication`.
- The slug's prefix and hints are `Slug` builder options (`.prefix("/articles/")`, `.hint(..)`, `.locked_hint(..)`), not `M::PUBLIC_PATH` and the lowercase label. A required `PUBLIC_PATH` const would have meant editing the drift test's fixture type in this phase. Phase 3 adds `PUBLIC_PATH` with the `contentType` prop and can default the prefix from it; Phase 4 can derive the hints from `LABEL`.
- `contentType` and `publication` are not sent yet; they arrive with the generic pages (Phase 3) and `Publishable` (Phase 4).
- `Text` had no `.multiline()` until the article summary needed it. `TextConfig` is `{ maxLength, multiline }`, and the input or textarea sets `maxlength` from it.
