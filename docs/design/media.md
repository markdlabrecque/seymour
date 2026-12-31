# Design: media uploads

Status: phases P1 (the media table and model), P2 (the upload resource and the Media page), P3 (the variants), P4 (the Media field, as the article's Image), P5 (deletion) and P6 (the image on the article page) of section 11 are built; the rest is not. Phase 9 of [field-adapter.md](field-adapter.md) section 10. It plugs into the `Media` row of section 4.4.

The owner answered all ten decisions in section 2. Application code starts only after this design merges.

Checked against laravel-rust 0.3.0's installed docs: `docs/filesystem.md`, `docs/requests.md`, `docs/validation.md` and `docs/middleware.md`. Each claim below names its section.

## 1. Problem

Articles and pages have no images. An editor needs to pick an existing image or upload a new one, give it alt text, and have the public page show it with a URL, alt text and dimensions.

Media is a library. One media file can be used by several entries, and no single entry owns it.

Non-goals for this design: video and documents, cropping by editors, browser-to-storage direct uploads (section 5), and revisions of a media file. A new file is a new media row. Entries keep a history of their saves (decision 6 in section 9 of field-adapter.md), but a version names a media row by ID and keeps no copy of the file.

## 2. Owner decisions

| # | Question | Options | Recommended default | What the default gives up | Status |
| --- | --- | --- | --- | --- | --- |
| M1 | Which disk holds media | (a) the `public` disk, served at `/storage`; (b) a private disk served only through signed temporary URLs | (a) | Access control: anyone with a media URL can fetch it. Media on a public page is public anyway | Answered: (a), as proposed |
| M2 | Largest accepted file | (a) 5 MB; (b) 10 MB; (c) 25 MB, which needs a `LimitUploads` on the route | (b) 10 MB | Large photos from a camera or scanner | Answered: (b), as proposed |
| M3 | Image variants | (a) none, pages serve the original; (b) fixed widths generated in a queued job at upload; (c) generated on request | (b) | (a) avoids a crate and a worker, but every page loads full-size originals. (c) puts resizing on the request path | Answered: (b), as proposed |
| M4 | Variant widths, in pixels | Any set. Suggested: 320, 800, 1600 | 320, 800, 1600 | Other sizes need a new variant, and existing media keeps the old set | Answered: 320, 800 and 1600, as proposed |
| M5 | Alt text on upload | (a) required; (b) optional, with a "decorative" tick | (a) required | Upload friction. Decorative images need an empty alt, which the tick would give | Answered: (b), changed from (a) |
| M6 | Who may upload and manage media | (a) any signed-in admin, as articles and pages allow today; (b) a policy per action | (a) | Finer control later needs a policy, which can be added then | Answered: (a), as proposed |
| M7 | Deleting media that an entry uses | (a) refuse while referenced, and name the entries; (b) clear the reference in those entries, then delete | (a) | Quick cleanup. Entries never lose an image without someone choosing it | Answered: (b), changed from (a) |
| M8 | Uploads that no entry uses | (a) keep them in the library; (b) delete them after a set number of days | (a) | Storage hygiene. (b) needs a scheduled sweep and can remove a file someone meant to use | Answered: (a), as proposed |
| M9 | How the file arrives | (a) multipart POST to `admin/media`, stored by the server; (b) `temporary_upload_url`, sent straight to the bucket | (a) | (b) saves server bandwidth on large files, but the server checks nothing before the file lands, and it only pays off on S3 | Answered: (a), as proposed |
| M10 | Where width and height come from | (a) read from the image when it is uploaded; (b) left empty, and the browser fills them in | (a) | (a) needs an image decoder crate. The same crate serves M3 | Answered: (a), as proposed |

Before an upload, the browser makes a JPEG, PNG or WebP over 10 MB or 40 megapixels smaller, at most 4096 pixels on its longer side, upright and under its own name (GH-100). It is written as JPEG at quality 0.9, unless it has transparency, which keeps it PNG or WebP. If the result is still over 10 MB, the page says so and uploads nothing. Other files, an animated GIF among them, and pictures the browser cannot read are sent as they are. The server's 10 MB and 40 megapixel checks are unchanged, and the full-size original is not stored.

The answers reach the build plan as follows. M1, M2, M5, M6, M9 and M10 shape the upload resource in phase P2. M3, M4 and M10 shape the variants in phase P3. M7 sets the foreign key in phase P4 and the deletion in phase P5.

## 3. What laravel-rust 0.3.0 provides

| Capability | What the installed docs say | Where |
| --- | --- | --- |
| Named disks | `local` (`storage/app/private`, the default), `public` (`storage/app/public`, served at `/storage`), and `s3`. Custom disks are added in `src/config/filesystems.rs`. | `filesystem.md`, Configuration |
| Mounts | A custom local disk serves nothing over HTTP until it has `.mount(..)`. `.public()` allows direct downloads. A route with the same path as a mount takes precedence. | `filesystem.md`, The public disk |
| Upload field | An `UploadedFile` field on a `#[laravel::input]` struct, received through `Valid<T>`. `Option<UploadedFile>` for an optional file. | `requests.md`, Retrieving uploaded files |
| Type from contents | `content_type()` and `extension()` read the file's first bytes, not the client's name. `client_name` and `client_extension` are what the browser claimed. | `requests.md`, File names, types, and extensions |
| Keeping an upload | `file.store(dir).disk(..)` returns the stored path, under a random name. `store_as` names the file. Never pass `client_name` to either. | `filesystem.md`, File uploads; `requests.md`, Keeping uploaded files |
| Form size | 16 MB and 20 files by default. `LimitUploads::megabytes(n)` raises the limit on one route. `SERVER_MAX_FILE_UPLOADS` sets the file count. | `requests.md`, Retrieving uploaded files; `middleware.md`, Body size |
| Image rule | `image` accepts JPEG, PNG, GIF, BMP and WebP, judged by contents. SVG fails it. `max_kilobytes(n)` sets the size limit. | `validation.md`, Files |
| Existence | `exists(Model::id)` or `exists("media", "id")`. `each(exists(..))` runs one query per item. | `validation.md`, Database records (around line 1198) |
| URLs | `storage::disk(name)?.url(path)` returns the public URL. On S3 it uses `AWS_URL` when set. | `filesystem.md`, File URLs |
| Temporary URLs | `storage::temporary_url(path, 5.minutes())` signs a URL for a private file. `temporary_upload_url` returns a direct-upload target. | `filesystem.md`, Temporary URLs |
| Delete | `storage::delete(path)`. A missing path succeeds without error, so a retry is safe. | `filesystem.md`, Deleting files |
| Tests | `storage::fake` replaces any disk with an empty temporary directory for one test. | `filesystem.md`, Testing |

**Not provided:** the installed docs have no image resizing, thumbnail or variant API, and no image dimensions on `UploadedFile`. A search of `docs/` for resize, thumbnail, variant and dimension found only unrelated pages (enum variants, search, errors). So M3 and M10 need an image crate, added with `cargo add` and checked against `deny.toml`. That is a dependency decision, and this design does not make it.

**Production constraint.** The docs say container disks reset on each deploy and are not shared between instances. Media on the local `public` disk therefore works only in development, or in production with a shared bucket. The `s3` feature is not enabled in `Cargo.toml` today (`features = ["database-postgres", "redis", "sqs"]`). Choosing an S3 bucket adds that feature.

## 4. Storage disk

With M1 (a), media files go on the `public` disk, under the path that `store("media")` generates. The path is saved on the media row.

- `public` already serves files at `/storage`, so no mount is added. `storage` is already in `RESERVED` (`src/routes/web.rs`), so no page can take `/storage/...`.
- With M1 (b), media would go on the built-in `local` disk (`storage/app/private`), which serves signed `temporary_url` links, as the disk table in `filesystem.md` says. A custom disk would need a `.mount(..)` path, and that path would go in `RESERVED`. Every page would then need a signed URL, which the public value (section 8) must carry.
- A dedicated media disk with its own `.mount("/media")` is not recommended. `/media` would then need a reserved slug, or a page with that slug would be unreachable.

## 5. Upload resource (multipart)

With M9 (a), media gets a resource of its own, under `admin/media`. It follows the handler rules in AGENTS.md: standard CRUD verbs, and a sub-resource only where the verbs do not fit.

| Route | Handler | Purpose |
| --- | --- | --- |
| `GET /admin/media` | `index` | One page of the library, as JSON for the picker and as a page |
| `GET /admin/media/{id}` | `show` | One media file as JSON, for a picker that shows the image already chosen |
| `POST /admin/media` | `store` | Multipart upload: file and alt text. Returns the new media as JSON with 201 |
| `PATCH /admin/media/{id}` | `update` | Change the alt text only |
| `DELETE /admin/media/{id}` | `destroy` | Delete under M7 (section 9) |

The `store` flow:

1. `Valid<StoreMedia>` checks the file and the alt text (section 6). Nothing is written before it passes.
2. Read the width and height (M10 a).
3. Write the upload to the `public` disk under a random name, without its metadata (see the list below); a HEIC or HEIF photograph is written as a JPEG (section 6.1). Its extension comes from the format its contents were read as.
4. Insert the media row in a transaction.
5. If the insert fails, `storage::delete` removes the stored file, so a failed request leaves no orphan.
6. Queue the variants (section 7).

The default 16 MB form limit covers M2 (b), so no `LimitUploads` is needed. M2 (c) would add one on this route only.

The picker and the field widget post to this route with `fetch`, and read the JSON. As built (phase P2):

- The image crate is `image`, with only its BMP, GIF, JPEG, PNG and WebP formats. Phase P3 uses the same crate.
- Width and height are the displayed size: a photograph whose EXIF orientation turns it a quarter has them swapped. Phase P3 has to apply the same orientation when it resizes. WebP is the exception: browsers ignore its EXIF orientation, so it is measured, stored and copied unturned (GH-46).
- A decorative image keeps no alt text: the upload and `PATCH` store `null`.
- `index` returns 24 media per page, newest first (`created_at`, then `id`). `?q=` finds alt text and the uploaded file's name, ignoring capitals, with `%` and `_` matching themselves. `?filter=no-alt` lists media with no alt text, or blank alt text, that is not decorative. A blank or unknown `q` or `filter` is dropped. It answers JSON (`{ media, currentPage, lastPage }`) to a request that asks for JSON, and the Media page (`media`, `links`, `q`, `filter`) to any other (GH-85).
- Each item carries `previewUrl`, the smallest copy, or the original while there are none, and `previewSrcset`, the copies alone. The original is left out of the `srcset` so that a list never loads it while a copy exists. The picker's tiles take `previewUrl` alone, so a high-density phone does not pick a larger copy for each. `url` stays the original.
- `show` returns one item in the same shape.
- `PATCH` returns the updated media as JSON. A field it leaves out keeps its value.
- Step 6 (phase P3) queues the job after the row is committed. If queueing fails, the upload still succeeds and the failure is logged.
- The stored file carries no metadata (`src/support/image_metadata.rs`), because the `public` disk serves it to anyone with its URL, and a phone writes where a photograph was taken into it. JPEG, PNG, WebP and GIF files keep only the parts that change how the image is shown: the pixels, the colour profile, transparency, animation and, in PNG, the pixel density. EXIF, XMP, IPTC, comments and text chunks go, and so does any part not on that list. BMP has no metadata.
- An EXIF orientation survives as a new EXIF block that holds the orientation alone, so the browser and the variants job still turn the image. A WebP's orientation goes with the rest of its metadata, because browsers do not turn a WebP. The pixels are copied, not encoded again, and a file with nothing to remove is stored byte for byte. `size_bytes` is the stored file's size.
- A JPEG loses what follows its end, where phones append further images (a depth map, or the gain map of an HDR photograph) that carry their own EXIF. Those photographs show as standard range.
- A file whose structure is too damaged to find its metadata is refused as not an image. One cut off partway is stored with what arrived, as before.
- Media uploaded before this change keeps its metadata.

Browser-to-storage uploads (M9 b) would replace step 3 with `temporary_upload_url`, and the server would check the file only after it lands. That is why the recommended default keeps the upload on the server.

## 6. Validation

| Input | Rule | Notes |
| --- | --- | --- |
| `file` | `required`, `max_kilobytes(n)` | `n` follows M2. The handler decodes the file by its contents, so a renamed text file fails. SVG fails and is excluded by design. There is no `image` rule, which would turn HEIC away. |
| `alt` | Optional under M5 (b), trimmed, `max_length(500)`. A `decorative` flag may be set instead of text, and the public value's `alt` is then empty. | 500 is a proposed limit, not an owner decision. |
| Pixel count | Reject when width times height is above a proposed 40 million pixels, or 50 million for HEIC and HEIF (section 6.1) | This guards against a small file that decodes to a very large image. The limit is proposed, not an owner decision. |
| Name | Never used for the path or the stored name. Its base name (the text after the last `/` or `\`, trimmed, at most 255 characters) is kept in `original_name`, for searching the library (GH-85). Media uploaded before has none. | The docs warn that the client name is untrusted. |
| Extension and type | Taken from the format the file was decoded as; `jpg` for HEIC and HEIF | Never from the name or type the browser sends. |

The public value never includes the client name: `original_name` is shown only in the admin, on the Media page and in the picker.

An upload that can't be decoded is told "The file must be a JPEG, PNG, GIF, WebP, BMP or HEIC image."

### 6.1 HEIC and HEIF photographs

An iPhone takes HEIC, which most browsers don't show, so the upload keeps a JPEG instead (GH-99, `src/support/heic.rs`). The HEIC file is not kept.

- A file is HEIF by its `ftyp` brand, whatever its name says.
- The main picture is decoded, turned upright as the file asks, converted from its colour profile (an iPhone's is Display P3) to sRGB, scaled to at most 4096 pixels on its longer side and encoded at JPEG quality 90. HDR photographs show as standard range. Transparency becomes white.
- The JPEG is written from the pixels alone: no location, camera details, time or orientation tag.
- The declared size is checked before decoding: at most 50 million pixels, so that a 48 megapixel photograph fits. The 10 MB limit of M2 applies to the HEIC file.
- Decoding runs off the request threads, one file at a time, because converting a 48 megapixel photograph takes the server's memory to about 760 MB.
- A damaged or unsupported file, and one holding several pictures (a burst or a sequence), gets a message at the field.
- The upload field's `accept` names `.heic` and `.heif`, except on an iPhone or iPad. There, leaving them out makes the phone convert the photograph to JPEG itself.

**Decoder.** `heifer`, pinned to an exact version. It was chosen because it is Rust only (no system library, no `unsafe`), is MIT or Apache-2.0, passes `deny.toml`, converts Display P3 to sRGB and reads an iPhone's tiled pictures. It is new, first published in October 2026, with essentially one author. If it is abandoned or proves wrong, the fallback is to call an installed `heif-dec` (libheif) and, where there is none, to refuse HEIC with a message asking for JPEG, as before this change. Its licence does not settle HEVC patent rights.

## 7. Image variants

Under M3 (b), the upload stores the original, and a queued job then writes one file per width in M4, keeping the aspect ratio and never upscaling. The public value's `url` is the original, and its `srcset` names the variants (section 8).

- Variant files sit beside the original: `media/{name}-{width}.{ext}`. The format is unchanged. Format conversion is out of scope.
- The media row keeps the variant paths in a `variants` jsonb column, keyed by width.
- Until the job finishes, the public value serves the original. No page depends on the job.
- A failed job leaves the original usable. It logs through `tracing`. A retry command is out of scope here.
- The crate is chosen at build time (M10). It goes through `cargo add`, `cargo deny` and `cargo shear`, as AGENTS.md requires.

As built (phase P3), in `src/jobs/make_variants.rs`:

- A width is made only when it is below the original's displayed width, so a narrow image has fewer variants or none.
- Animated images get no variants, because resizing drops animation: every GIF, and a PNG or WebP that holds an animation (from phase P6). Their pages serve the original alone.
- The job turns each variant as the original's EXIF orientation asks, except for a WebP, whose orientation browsers ignore, and writes no EXIF. It keeps the original's colour profile.
- JPEG variants are saved at quality 85. WebP variants are lossless, the only WebP encoding the `image` crate has, so one made from a lossy original can be large for its width.
- A job that fails keeps no variant files and leaves `variants` empty. It is not retried.
- The job needs a queue worker (`npm run dev` starts one). Media uploaded before this phase has no variants.
- `Cargo.toml` optimizes the `image` crate in development builds, where a 40 million pixel resize otherwise takes about half a minute.

Under M3 (a), there are no variants and no crate for them. Under M3 (c), the same crate runs on request, which puts the cost on the page load.

## 8. Public URLs

- The public `url` is `disk.url(path)` on the `public` disk. That gives `/storage/media/...` on this host. With S3 it uses `AWS_URL`, so a CDN can serve it.
- The public value is `{ url, alt, width, height }`, as section 4.4 says, plus `srcset`. Its `url` is the original. Serving `srcset` was decided when the build was planned.
- Public pages batch-load media, as phase 8 batch-loads references, so a page with many images makes no query per image.
- Page slugs cannot shadow `/storage/...` because `storage` is already in `RESERVED`.
- Cache headers are out of scope here.

Under M1 (b), `url` becomes `temporary_url(path, ..)`, which is signed and expires. Public pages would then re-sign on every render.

As built (phase P6), in `src/content/fields/media.rs`:

- `public_images` loads the media for a slice of entries in one query, as `published_targets` does for references. The article page uses it for its one article, and the article list for the thumbnail beside each row. A thumbnail has an empty `alt`, because the title beside it names the article.
- `srcset` lists each variant with its width, then the original with its own, because a browser ignores `src` beside width descriptors. It is `null` when there are no variants.
- `alt` is empty for a decorative image, and for one with no alt text.

Body images (GH-86):

- A rich-text body can hold `{ "type": "image", "attrs": { "mediaId": 4, "caption": "…" } }` as a block between paragraphs, in a list or in a quote. The caption is optional. The body stores no URL and no alt text, so it never goes stale when the library changes.
- `public_images_by_id` loads the media for a list of ids in one query, and runs none for an empty list. `public_body_html` uses it once per body, and the feed once for all its articles, rewriting `/storage/...` URLs to absolute ones with `site_url`.
- A body image draws as `<figure>` with `srcset` and `sizes` (`RichText::IMAGE_SIZES`, the body column's width) when there are variants, and `<figcaption>` when there is a caption. An image whose media is gone draws nothing. Descriptions and excerpts leave images and captions out.
- Saving a body that names an id missing from the library is refused at the field (`KnownMedia`). The editor says such an image could not be loaded, with a Remove button, so the body can be saved again.
- In the editor, the toolbar's Image button opens the library picker. Pasting or dropping an image file (JPEG, PNG, GIF, WebP, BMP or HEIC) opens a panel above the text that asks for alt text, or Decorative, and uploads once it has one, through `POST /admin/media` with the same limits and errors as the Media page, and inserts the image where it was pasted, or between the blocks where it was dropped. Cancel inserts nothing. A paste that carries text is pasted as text, even when a picture of it comes along, as from a spreadsheet.
- Pasted text is reshaped by `cleanPastedHtml` (`resources/js/components/rich-text/paste.ts`): an `h1` becomes an h2, `h4` to `h6` become h3, each table row becomes one paragraph with its cells joined by ` | `, and images are left out. The editor then says how many pasted images were left out, since body images only come from the library.
- Plain text pasted with no HTML beside it that holds a Markdown heading, list, quote, fence or link is converted by `markdown.ts` (GH-122) and reshaped the same way; HTML written in it stays text. One undo returns the text as written. Ctrl+Shift+V, and pasting inside code, never convert.

## 9. Deletion

Under M7 (b), deleting a media row clears the Media field in each entry that uses it, then deletes the files. Entries lose the image without a refusal, so the admin view lists the entries that will be cleared before the delete runs.

- The Media field's column is a foreign key to `media.id` with `on delete set null` (section 10). The database clears each reference in the same transaction as the row delete.
- The row is deleted in a transaction. The original and its variants are removed with `storage::delete` after the commit. A missing file counts as deleted, so a retry is safe.
- If a file delete fails after the row is gone, the file is an orphan. It is logged, and M8 decides whether a sweep removes it.
- Deleting media never deletes an entry. It only clears the reference.
- The same rule covers images in the rows of images and text of a page or an article: each row's `image_id` is set to `null`, the row keeps its text and place, and the list of entries names the entry.
- An image in body text is not cleared: the body keeps the id and draws nothing there, and the editor asks for the image to be removed before the body is saved again (GH-86).

As built (phase P5):

- `GET /admin/media/{id}/entries` (`src/http/handlers/admin/media_entries.rs`) lists the entries whose media field names the file, or whose body text holds it as an image (GH-86). The Media page shows them in its confirmation before `DELETE /admin/media/{id}`.
- A content type with a media field has to be named in that handler, as Article and Page are.
- Clearing a reference leaves the entry's `updated_at` as it was.
- A resize job still running when its media is deleted removes the variants it wrote.

## 10. How a Media field plugs into the field adapter

This maps the `Media` row of field-adapter.md 4.4 to the design above.

| 4.4 says | This design |
| --- | --- |
| Column `Option<u64>`, a foreign id to a `media` table | An `Option<u64>` column named for what it holds (`articles.image_id`), a foreign key to `media.id` with `on delete set null` (M7 b) |
| Rule `exists_in(media, id)` | `exists("media", "id")`. The framework's name for the rule is `exists`. `exists_in` is the name field-adapter.md uses, and it means the same thing. |
| Widget `media`: pick or upload | A picker that reads `GET /admin/media` (a lazy prop, or a JSON search route, as Reference does in phase 8), plus an upload that posts to `POST /admin/media` and selects the returned id |
| `public_value` `{ url, alt, width, height }` | Read from the media row, batch-loaded by the public handler (section 8) |

What a new field file touches, as 4.4 requires:

- One Rust file, `src/content/fields/media.rs`.
- One React widget, `resources/js/components/fields/`.
- One line in the `kinds()` list, which generates the TypeScript schema.
- One line in the registry.

The core pipeline, handlers, form and pages stay as they are (Section 5 of field-adapter.md). `every_content_type_matches_its_table` checks that the column exists and that its nullability matches the field's optionality.

Media is not a content type. It is a library with its own resource, as section 5 describes, so it does not implement `ContentType`.

As built (phase P4):

- The field type is `MediaField`, and Article has one, the optional Image. Pages have none.
- The picker reads one page of the library from `GET /admin/media` only once it is opened, and searches and pages it there. The image already chosen comes from `GET /admin/media/{id}`, read once, so the edit form never reads the library to show it, and the choice stays shown while the pages change (GH-85).
- `public_value` is `null`. The public handler reads the media row with `public_images` (section 8).
- The widget and the Media page share the upload fields (`resources/js/components/admin/MediaUpload.tsx`).

The Media field needs two earlier phases: `Field::public_value` from phase 6, and the picker and options pattern from phase 8.

## 11. Phased build plan

This plan starts after the owner answers section 2. Each phase is one pull request into `develop`, and `scripts/check` passes before each merge.

| # | PR | Scope | Needs first | How it is verified |
| --- | --- | --- | --- | --- |
| 9 | This document | The design and the owner decisions, answered in section 2 | Nothing | Review |
| P1 | Media table and model | Migration (`id`, `disk`, `path`, `mime`, `size_bytes`, `width`, `height`, `alt`, `decorative`, `variants` jsonb, timestamps), model, factory | Phase 9 merged | Migration test. Factory test |
| P2 | Upload resource | `admin/media` `index`, `store`, `update` (alt text and the decorative flag). Disk, size and validation from sections 4 to 6 | P1 | Feature tests with a real PNG fixture on `storage::fake`: store, read back, reject a non-image, reject SVG, reject an oversize file, accept a missing alt with or without the decorative flag. Confirm the file exists on the disk and the row matches it |
| P3 | Variants | Queued job, the image crate, the `variants` column | P2 | Job test on a real fixture: each width is produced, no upscaling, original still served when the job fails |
| P4 | Media field | `media.rs`, the picker and upload widget, the foreign key with `on delete set null`, the `kinds()` line, the registry line | Phases 6 and 8 merged, and P2 | Unit tests. Feature test for `exists` on save. Schema drift test. A manual browser check of pick and upload |
| P5 | Deletion | `destroy` under M7 (b): clear the references, then delete; post-commit file removal | P4 | Feature tests: the references are cleared, the admin view names the entries first, an unreferenced row is deleted with its files, and a retry after a missing file succeeds |
| P6 | Public rendering | `public_value` batch loading for pages, public page output | Phase 6 merged, and P4 | Public page feature test renders `url`, `alt`, `width` and `height`. Query-count check. `scripts/public-bundle-check.mjs` passes |

The `s3` feature is not part of P1. If a shared bucket is chosen for production (section 3), the build adds it in its own step.

## 12. Risks

- **Production storage.** The local disk resets on each deploy (section 3). Production needs a shared bucket before any upload is kept.
- **Image size.** A small file can decode to a very large image. The pixel limits in section 6 guard against it.
- **Orphan files.** A failed insert or a failed delete can leave a file with no row. Steps 5 and 9 contain both, and M8 decides whether a sweep removes what is left.
- **Dependency.** M3 and M10 add an image crate. It needs `cargo deny` and `cargo shear` to pass.
