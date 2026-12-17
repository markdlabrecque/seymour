import { useForm, usePage, type InertiaFormProps } from '@inertiajs/react';
import { useEffect, useRef, useState, type FormEvent } from 'react';

import DraftOffer from '@/components/admin/DraftOffer';
import { draftScope, schemaFingerprint, useDraft } from '@/components/admin/drafts';
import SaveConflict from '@/components/admin/SaveConflict';
import SaveFailure from '@/components/admin/SaveFailure';
import { useSaveFailure } from '@/components/admin/saveFailure';
import { keepsForm, useUnsavedWarning } from '@/components/admin/useUnsavedWarning';
import { isSaveShortcut, scrollToClear, stickyInsets, useStickyInset } from '@/components/admin/stickyBars';
import { seenIn, type Seen } from '@/components/admin/version';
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
    /** What a stored entry's save is checked against. A new entry has no version yet. */
    stored?: {
        seen: Seen;
        /** The version the server holds, as far as this page has heard. */
        latest: string;
        onSeen: (seen: Seen) => void;
    };
}

export default function EntryForm({ form, schemaVersion, fields, action, submitLabel, stored }: Props) {
    const errors: Record<string, string | undefined> = form.errors;
    const outdated = schemaVersion !== FIELD_SCHEMA_VERSION;

    const { failure, visitOptions } = useSaveFailure();
    const editor = usePage().props.auth.user?.id ?? 0;
    const draft = useDraft({
        scope: draftScope(editor, action.url),
        schema: schemaFingerprint(schemaVersion, fields),
        values: form.data,
        dirty: form.isDirty,
        version: stored?.seen.version,
    });
    // "Save mine anyway" writes over the copy the refusal was about, not one that arrived later.
    const [refusal, setRefusal] = useState({ errors: form.errors, version: stored?.latest });
    if (refusal.errors !== form.errors) setRefusal({ errors: form.errors, version: stored?.latest });
    // Widgets read some things only as they mount, so a restored copy mounts them afresh.
    const [restores, setRestores] = useState(0);
    const [notice, setNotice] = useState('');
    const formElement = useRef<HTMLFormElement>(null);
    const submitButton = useRef<HTMLButtonElement>(null);
    const saveBar = useRef<HTMLDivElement>(null);

    useUnsavedWarning(form.isDirty);
    useStickyInset(saveBar, 'bottom');

    // Capture phase, so the shortcut works from any field, whatever the field does with keys itself.
    // It goes through the Save button's own path, so it never publishes.
    useEffect(() => {
        function onKeyDown(event: KeyboardEvent) {
            if (!isSaveShortcut(event)) return;
            event.preventDefault();
            if (event.repeat || form.processing || outdated) return;
            formElement.current?.requestSubmit(submitButton.current);
        }
        window.addEventListener('keydown', onKeyDown, true);
        return () => window.removeEventListener('keydown', onKeyDown, true);
    }, [form.processing, outdated]);

    // The browser leaves a field the Save bar only partly covers where it is. The editor's caret and the
    // bars' own controls look after themselves.
    useEffect(() => {
        function onKeyUp({ key, target }: KeyboardEvent) {
            if (key !== 'Tab' || !(target instanceof HTMLElement) || !formElement.current?.contains(target)) return;
            if (target.isContentEditable || target.closest('[data-sticky-bar]')) return;
            const delta = scrollToClear(target.getBoundingClientRect(), window.innerHeight, stickyInsets());
            if (delta !== 0) window.scrollBy(0, delta);
        }
        window.addEventListener('keyup', onKeyUp);
        return () => window.removeEventListener('keyup', onKeyUp);
    }, []);

    // The button that was pressed has gone, so the focus moves to the first field.
    useEffect(() => {
        if (notice) formElement.current?.querySelector<HTMLElement>('input, textarea')?.focus();
    }, [notice, restores]);

    function restore() {
        if (!draft.offer) return;
        const question = 'Replace what you have typed here with the unsaved writing?';
        if (form.isDirty && !window.confirm(question)) return;

        const { values, version } = draft.offer.draft;
        // Writing from before someone else's save must not replace that save unasked.
        if (stored && version && version !== stored.seen.version) stored.onSeen({ version, values: null });
        form.setData((current) => ({ ...current, ...values }));
        draft.restored();
        setRestores(restores + 1);
        setNotice(`Restored your unsaved writing. Press ${submitLabel} to keep it.`);
    }

    function discard() {
        draft.discard();
        setNotice('Discarded the unsaved writing.');
    }

    // A field owns its name and every path below it, such as `body.content.0`.
    function errorsFor(name: string) {
        return Object.fromEntries(Object.entries(errors).filter(([key]) => key === name || key.startsWith(`${name}.`)));
    }

    function save(version: string | undefined) {
        if (outdated) return;
        const sent = form.data;

        form.transform((data) => (version ? { ...data, updated_at: version } : data));
        form.submit(action.method, action.url, {
            ...keepsForm,
            ...visitOptions('Not saved', submitLabel),
            preserveScroll: true,
            // The server cleans values, such as trimming a title or lowercasing a slug, so its copy
            // is the new baseline. Anything typed while the save was in flight stays unsaved...
            onSuccess: (page) => {
                const entry = page.props['entry'] as Entry | undefined;
                // A new entry's form has gone by now. A stored one's copy goes once it is clean.
                if (action.method === 'post') draft.saved();
                if (action.method !== 'put' || !entry) return;
                stored?.onSeen(seenIn(entry));

                const saved = startingValues(fields, { ...entry, values: { ...sent, ...entry.values } });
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

    function submit(event: FormEvent) {
        event.preventDefault();
        save(stored?.seen.version);
    }

    return (
        <form ref={formElement} onSubmit={submit} noValidate className="space-y-6">
            {draft.offer && (
                <DraftOffer
                    savedAt={draft.offer.draft.savedAt}
                    older={draft.older}
                    disabled={outdated}
                    onRestore={restore}
                    onDiscard={discard}
                />
            )}
            <output className="sr-only">{notice}</output>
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
                        key={`${schema.name}:${restores}`}
                        schema={schema}
                        value={form.data[schema.name] ?? null}
                        onChange={(value) => form.setData(schema.name, value)}
                        onLoad={(value) => {
                            // A restored value is the editor's own unsaved writing, never the stored one.
                            if (restores > 0) return;
                            form.setData(schema.name, value);
                            form.setDefaults(schema.name, value);
                        }}
                        error={Object.values(below)[0]}
                        errors={below}
                        source={typeof source === 'string' ? source : undefined}
                    />
                );
            })}
            {errors['updated_at'] && (
                <SaveConflict
                    message={errors['updated_at']}
                    currentUrl={`${action.url}/edit`}
                    saving={form.processing || outdated}
                    onSaveAnyway={() => save(refusal.version)}
                />
            )}
            <div
                ref={saveBar}
                data-sticky-bar
                className="sticky bottom-0 z-10 -mx-3 flex flex-wrap items-center gap-3 border-t border-zinc-200 bg-white p-3"
            >
                <button
                    ref={submitButton}
                    type="submit"
                    title="Save (Ctrl+S)"
                    aria-keyshortcuts="Control+S Meta+S"
                    disabled={form.processing || outdated}
                    className="rounded-md bg-zinc-900 px-4 py-2 font-medium text-white hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900 disabled:opacity-60"
                >
                    {form.processing ? 'Saving…' : submitLabel}
                </button>
                {form.isDirty && <span className="text-sm text-zinc-500">Unsaved changes</span>}
                <SaveFailure failure={failure} />
                {/* The field that was refused can be far above this bar. A stale copy has its own notice. */}
                <output className="text-sm text-red-700">
                    {Object.keys(errors).some((key) => key !== 'updated_at') && (
                        <>
                            <strong className="font-semibold">Not saved.</strong> Check the message by the field.
                        </>
                    )}
                </output>
            </div>
        </form>
    );
}
