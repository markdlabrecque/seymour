import type { FieldSchema } from './schema';

export type FieldKind = FieldSchema['kind'];

export type SchemaOf<K extends FieldKind> = Extract<FieldSchema, { kind: K }>;

/**
 * A field's value in the form: the JSON the server sent, or what its widget produced since.
 * Objects stay opaque, because Inertia's form types recurse into them.
 */
export type FieldValue = string | number | boolean | null | object;

export type FieldValues = Record<string, FieldValue>;

export interface WidgetProps<K extends FieldKind = FieldKind> {
    schema: SchemaOf<K>;
    /** Each widget narrows the value to the type it edits. */
    value: FieldValue;
    onChange: (value: FieldValue) => void;
    /** A widget that normalizes its value on mount reports it here, so the form doesn't start dirty. */
    onLoad: (value: FieldValue) => void;
    /** The first error at the field's name or below it. */
    error: string | undefined;
    /** Every error at the field's name or below it, by its path, such as `image_texts.1.text`. */
    errors: Record<string, string | undefined>;
    /** The value of the field this one is filled from, on a form that fills it. */
    source: string | undefined;
}

export const inputClass =
    'block w-full min-w-0 rounded-xl border border-transparent bg-sunk px-3.5 py-2.5 text-base transition duration-200 focus:border-accent focus:bg-surface focus:outline-4 focus:outline-accent-soft aria-invalid:border-danger disabled:opacity-60';
