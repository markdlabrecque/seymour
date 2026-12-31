// Generated from the Rust field types by `src/content/schema.rs`. Don't edit it by hand:
// run `UPDATE_FIELD_SCHEMA=1 cargo test --lib content::schema` after changing them.

export const FIELD_SCHEMA_VERSION = 1;

export type TextConfig = { maxLength: number | null, multiline: boolean, };

export type SlugConfig = { maxLength: number, prefix: string, locked: boolean, hint: string, lockedHint: string, 
/**
 * The name of the field a new entry's slug is filled from.
 */
source: string | null, };

export type RichTextConfig = { 
/**
 * Where the editor picks images from, as the media widget does.
 */
libraryUrl: string, 
/**
 * Where the link box searches entries by title, one options route per type.
 */
linkOptionsUrls: Array<string>, };

export type BooleanConfig = Record<symbol, never>;

export type DateConfig = Record<symbol, never>;

export type ReferenceConfig = { optionsUrl: string, 
/**
 * The entry being edited, when it is of the target's type and so can't be picked.
 */
excludedId: number | null, };

export type MediaConfig = { 
/**
 * Lists the library with `GET` and takes an upload with `POST`.
 */
libraryUrl: string, };

export type ImageTextConfig = { 
/**
 * Lists the library with `GET` and takes an upload with `POST`.
 */
libraryUrl: string, 
/**
 * What holds the rows, such as `"a page"`.
 */
holder: string, maxRows: number, maxLength: number, };

export type TagsConfig = { suggestionsUrl: string, maxTags: number, maxLength: number, };

export type StoredTag = { id: number, name: string, };

export type FieldSchemaOf<C> = { name: string, label: string, required: boolean, initial: unknown, config: C, };

export type FieldSchema =
    | (FieldSchemaOf<TextConfig> & { kind: 'text' })
    | (FieldSchemaOf<SlugConfig> & { kind: 'slug' })
    | (FieldSchemaOf<RichTextConfig> & { kind: 'richText' })
    | (FieldSchemaOf<BooleanConfig> & { kind: 'boolean' })
    | (FieldSchemaOf<DateConfig> & { kind: 'date' })
    | (FieldSchemaOf<ReferenceConfig> & { kind: 'reference' })
    | (FieldSchemaOf<MediaConfig> & { kind: 'media' })
    | (FieldSchemaOf<ImageTextConfig> & { kind: 'imageText' })
    | (FieldSchemaOf<TagsConfig> & { kind: 'tags' });

export type PublicationStatus = 'draft' | 'scheduled' | 'published';

export type Publication = { status: PublicationStatus, publishedAt: string | null, canSchedule: boolean, };

export type Entry = { id: number, values: Record<string, unknown>, publicUrl: string | null, previewUrl: string | null, publication: Publication | null, updatedAt: string, };

export type ContentType = { label: string, plural: string, adminPath: string, createLabel: string, };
