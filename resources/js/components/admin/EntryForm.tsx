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
    /** A live entry: Save holds the edit, and the form offers Publish changes and Discard edits. */
    live?: boolean;
}

/** The buttons that write a stored entry. Each names what it does when it fails or is refused. */
type Button = 'save' | 'publish' | 'discard';

/** What the editor writes comes first, in a card of its own; slug, date, image, tags and the rest follow. */
const WRITING: FieldSchema['kind'][] = ['text', 'richText', 'imageText'];

function sections(fields: FieldSchema[]) {
    const writing = fields.filter(({ kind }) => WRITING.includes(kind));
    const details = fields.filter(({ kind }) => !WRITING.includes(kind));

    return [
        { title: 'Writing', fields: writing },
        { title: 'Details', fields: details },
    ].filter(({ fields: group }) => group.length > 0);
}

const DISCARD_QUESTION = 'Discard the edits that are not live yet, and show the live text again?';

const button =
    'rounded-full px-4 py-2 font-medium transition duration-200 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent disabled:opacity-60';

export default function EntryForm({ form, schemaVersion, fields, action, submitLabel, stored, live = false }: Props) {
    const errors: Record<string, string | undefined> = form.errors;
    const outdated = schemaVersion !== FIELD_SCHEMA_VERSION;
    const labels = {
        save: { failed: 'Not saved', retry: submitLabel, anyway: 'Save mine anyway' },
        publish: { failed: 'Not published', retry: 'Publish changes', anyway: 'Publish mine anyway' },
        discard: { failed: 'Not discarded', retry: 'Discard edits', anyway: 'Discard anyway' },
    } satisfies Record<Button, unknown>;
    // A refusal's "anyway" repeats the button that was refused.
    const [pressed, setPressed] = useState<Button>('save');
    // Discarding loads the live values, which widgets read only as they mount.
    const [loads, setLoads] = useState(0);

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
    // Shows a check mark in the Save bar for a moment after a save, until the editor types again.
    const [saved, setSaved] = useState(false);
    const formElement = useRef<HTMLFormElement>(null);
    const submitButton = useRef<HTMLButtonElement>(null);
    const saveBar = useRef<HTMLDivElement>(null);

    useUnsavedWarning(form.isDirty);
    if (saved && form.isDirty) setSaved(false);
    useEffect(() => {
        if (!saved) return;
        const timer = window.setTimeout(() => setSaved(false), 3000);
        return () => window.clearTimeout(timer);
    }, [saved]);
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

    // On a live entry the server holds a plain save, so Save needs no route of its own.
    function save(version: string | undefined, button: Button = 'save') {
        if (outdated) return;
        setPressed(button);
        const sent = form.data;
        const held = `${action.url}/held-edit`;
        const [method, url]: ['post' | 'put' | 'delete', string] =
            button === 'publish'
                ? ['post', held]
                : button === 'discard'
                  ? ['delete', held]
                  : [action.method, action.url];

        form.transform((data) => {
            const body = button === 'discard' ? {} : data;
            return version ? { ...body, updated_at: version } : body;
        });
        form.submit(method, url, {
            ...keepsForm,
            ...visitOptions(labels[button].failed, labels[button].retry),
            preserveScroll: true,
            // The server cleans values, such as trimming a title or lowercasing a slug, so its copy
            // is the new baseline. Anything typed while the save was in flight stays unsaved...
            onSuccess: (page) => {
                if (button === 'save') setSaved(true);
                const entry = page.props['entry'] as Entry | undefined;
                // A new entry's form has gone by now. A stored one's copy goes once it is clean.
                if (action.method === 'post') draft.saved();
                if (action.method !== 'put' || !entry) return;
                stored?.onSeen(seenIn(entry));

                if (button === 'discard') {
                    const live = startingValues(fields, entry);
                    form.setData(live);
                    form.setDefaults(live);
                    setLoads(loads + 1);
                    return;
                }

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
                <p role="alert" className="rounded-md border border-warn/30 bg-warn-soft px-3 py-2 text-sm text-warn">
                    This editor is out of date for the server. Reload the page before making changes.
                </p>
            )}
            {sections(fields).map(({ title, fields: group }) => (
                <section
                    key={title}
                    aria-labelledby={`section-${title}`}
                    className="animate-rise space-y-5 rounded-3xl border border-line bg-surface p-5 backdrop-blur-md"
                >
                    <h2 id={`section-${title}`} className="text-sm font-semibold">
                        {title}
                    </h2>
                    {group.map((schema) => {
                        const below = errorsFor(schema.name);
                        // Only a new entry's slug follows its source: a stored address may already be shared.
                        const from = action.method === 'post' && schema.kind === 'slug' ? schema.config.source : null;
                        const source = from ? form.data[from] : undefined;

                        return (
                            <FieldWidget
                                key={`${schema.name}:${restores}:${loads}`}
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
                </section>
            ))}
            {errors['updated_at'] && (
                <SaveConflict
                    message={errors['updated_at']}
                    currentUrl={`${action.url}/edit`}
                    saving={form.processing || outdated}
                    onSaveAnyway={() => save(refusal.version, pressed)}
                    label={labels[pressed].failed}
                    anywayLabel={labels[pressed].anyway}
                />
            )}
            <div
                ref={saveBar}
                data-sticky-bar
                className="pointer-events-none sticky bottom-0 z-10 flex justify-center py-3"
            >
                <div className="pointer-events-auto flex w-max max-w-full flex-wrap items-center gap-2 rounded-[28px] border border-line bg-pop/90 p-1.5 shadow-[0_16px_40px_-14px_rgb(10_60_50/0.45)] backdrop-blur-xl sm:rounded-full">
                    <span className="flex min-w-32 items-center gap-2 pl-3.5 text-sm text-muted">
                        {form.isDirty ? (
                            <>
                                <span aria-hidden="true" className="size-2 animate-pop rounded-full bg-warn" />
                                Unsaved changes
                            </>
                        ) : (
                            saved && (
                                <>
                                    <svg
                                        aria-hidden="true"
                                        viewBox="0 0 16 16"
                                        className="adm-check size-4 text-ok"
                                        fill="none"
                                        stroke="currentColor"
                                        strokeWidth="2"
                                        strokeLinecap="round"
                                        strokeLinejoin="round"
                                    >
                                        <path
                                            d="M3 8.5 6.5 12 13 4.5"
                                            strokeDasharray="20"
                                            strokeDashoffset="20"
                                            className="animate-draw"
                                        />
                                    </svg>
                                    Saved
                                </>
                            )
                        )}
                    </span>
                    <button
                        ref={submitButton}
                        type="submit"
                        title="Save (Ctrl+S)"
                        aria-keyshortcuts="Control+S Meta+S"
                        disabled={form.processing || outdated}
                        className={`${button} bg-accent text-accent-fg hover:brightness-110`}
                    >
                        {form.processing && pressed === 'save' ? (
                            <>
                                <span
                                    aria-hidden="true"
                                    className="mr-2 inline-block size-3.5 animate-spin-fast rounded-full border-2 border-current border-r-transparent align-[-2px]"
                                />
                                Saving…
                            </>
                        ) : (
                            submitLabel
                        )}
                    </button>
                    {live && (
                        <>
                            <button
                                type="button"
                                disabled={form.processing || outdated}
                                onClick={() => save(stored?.seen.version, 'publish')}
                                className={`${button} bg-ok text-ok-fg hover:brightness-110`}
                            >
                                {form.processing && pressed === 'publish' ? 'Publishing…' : 'Publish changes'}
                            </button>
                            <button
                                type="button"
                                disabled={form.processing || outdated}
                                onClick={() => {
                                    if (window.confirm(DISCARD_QUESTION)) save(stored?.seen.version, 'discard');
                                }}
                                className={`${button} border border-line bg-surface hover:bg-sunk`}
                            >
                                {form.processing && pressed === 'discard' ? 'Discarding…' : 'Discard edits'}
                            </button>
                        </>
                    )}
                    <SaveFailure failure={failure} />
                    {/* The field that was refused can be far above this bar. A stale copy has its own notice. */}
                    <output className="text-sm text-danger">
                        {Object.keys(errors).some((key) => key !== 'updated_at') && (
                            <>
                                <strong className="font-semibold">Not saved.</strong> Check the message by the field.
                            </>
                        )}
                    </output>
                </div>
            </div>
        </form>
    );
}
