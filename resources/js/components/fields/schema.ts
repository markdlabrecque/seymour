// Generated from the Rust field types by `src/content/schema.rs`. Don't edit it by hand:
// run `UPDATE_FIELD_SCHEMA=1 cargo test --lib content::schema` after changing them.

export const FIELD_SCHEMA_VERSION = 1;

export type TextConfig = { maxLength: number | null, };

export type SlugConfig = { maxLength: number, prefix: string, locked: boolean, hint: string, lockedHint: string, };

export type RichTextConfig = Record<symbol, never>;

export type FieldSchemaOf<C> = { name: string, label: string, required: boolean, initial: unknown, config: C, };

export type FieldSchema =
    | (FieldSchemaOf<TextConfig> & { kind: 'text' })
    | (FieldSchemaOf<SlugConfig> & { kind: 'slug' })
    | (FieldSchemaOf<RichTextConfig> & { kind: 'richText' });

export type Entry = { id: number, values: Record<string, unknown>, };
