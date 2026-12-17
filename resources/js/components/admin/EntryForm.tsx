import { useForm, type InertiaFormProps } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { keepsForm, useUnsavedWarning } from '@/components/admin/useUnsavedWarning';
import FieldWidget from '@/components/fields/registry';
import { FIELD_SCHEMA_VERSION, type Entry, type FieldSchema } from '@/components/fields/schema';
import type { FieldValue, FieldValues } from '@/components/fields/types';

export type EntryFormState = InertiaFormProps<FieldValues>;

// Field values are JSON from the server, which Inertia's form data accepts as it is.
function startingValues(fields: FieldSchema[], entry: Entry | undefined): FieldValues {
    return Object.fromEntries(
        fields.map(({ name, initial }) => [name, (entry ? entry.values[name] : initial) as FieldValue]),
    );
}

/** The form state for a new entry, or for `entry` when it is given. */
export function useEntryForm(fields: FieldSchema[], entry?: Entry): EntryFormState {
    return useForm<FieldValues>(startingValues(fields, entry));
}

interface Props {
    form: EntryFormState;
    schemaVersion: number;
    fields: FieldSchema[];
    action: { method: 'post' | 'put'; url: string };
    submitLabel: string;
}

export default function EntryForm({ form, schemaVersion, fields, action, submitLabel }: Props) {
    const errors: Record<string, string | undefined> = form.errors;
    const outdated = schemaVersion !== FIELD_SCHEMA_VERSION;

    useUnsavedWarning(form.isDirty);

    // A field owns its name and every path below it, such as `body.content.0`.
    function errorsFor(name: string) {
        return Object.fromEntries(Object.entries(errors).filter(([key]) => key === name || key.startsWith(`${name}.`)));
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        if (outdated) return;
        const sent = form.data;

        form.submit(action.method, action.url, {
            ...keepsForm,
            preserveScroll: true,
            // The server cleans values, such as trimming a title or lowercasing a slug, so its copy
            // is the new baseline. Anything typed while the save was in flight stays unsaved...
            onSuccess: (page) => {
                const stored = page.props['entry'] as Entry | undefined;
                if (action.method !== 'put' || !stored) return;

                const saved = startingValues(fields, { ...stored, values: { ...sent, ...stored.values } });
                form.setData((current) => {
                    const next = { ...current };
                    for (const [name, value] of Object.entries(saved)) {
                        if (current[name] === sent[name]) next[name] = value;
                    }
                    return next;
                });
                form.setDefaults(saved);
            },
        });
    }

    return (
        <form onSubmit={submit} noValidate className="space-y-6">
            {outdated && (
                <p
                    role="alert"
                    className="rounded-md border border-amber-300 bg-amber-50 px-3 py-2 text-sm text-amber-900"
                >
                    This editor is out of date for the server. Reload the page before making changes.
                </p>
            )}
            {fields.map((schema) => {
                const below = errorsFor(schema.name);
                // Only a new entry's slug follows its source: a stored address may already be shared.
                const from = action.method === 'post' && schema.kind === 'slug' ? schema.config.source : null;
                const source = from ? form.data[from] : undefined;

                return (
                    <FieldWidget
                        key={schema.name}
                        schema={schema}
                        value={form.data[schema.name] ?? null}
                        onChange={(value) => form.setData(schema.name, value)}
                        onLoad={(value) => {
                            form.setData(schema.name, value);
                            form.setDefaults(schema.name, value);
                        }}
                        error={Object.values(below)[0]}
                        errors={below}
                        source={typeof source === 'string' ? source : undefined}
                    />
                );
            })}
            <div className="flex items-center gap-3">
                <button
                    type="submit"
                    disabled={form.processing || outdated}
                    className="rounded-md bg-zinc-900 px-4 py-2 font-medium text-white hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900 disabled:opacity-60"
                >
                    {form.processing ? 'Saving…' : submitLabel}
                </button>
                {form.isDirty && <span className="text-sm text-zinc-500">Unsaved changes</span>}
            </div>
        </form>
    );
}
