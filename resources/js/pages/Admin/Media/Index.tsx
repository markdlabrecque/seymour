import { Link, router, useHttp } from '@inertiajs/react';
import { useCallback, useEffect, useId, useRef, useState, type FormEvent } from 'react';

import {
    AltFields,
    mediaDescription,
    MediaPreview,
    primaryButton,
    UploadFields,
    useMediaUpload,
    type MediaItem,
} from '@/components/admin/MediaUpload';
import { keepsForm, useUnsavedWarning } from '@/components/admin/useUnsavedWarning';
import Pagination, { type PageLink } from '@/components/Pagination';
import AdminLayout from '@/layouts/AdminLayout';

const sizeFormat = new Intl.NumberFormat('en', { maximumFractionDigits: 1 });

function formatSize(bytes: number) {
    return bytes < 1024 * 1024
        ? `${sizeFormat.format(Math.max(1, Math.round(bytes / 1024)))} KB`
        : `${sizeFormat.format(bytes / (1024 * 1024))} MB`;
}

/** Shows the library as the server has it now, keeping any alt text still being typed in other cards. */
function reloadLibrary() {
    router.reload({ only: ['media', 'links'], ...keepsForm });
}

type MediaFilter = 'no-alt';

interface Props {
    media: MediaItem[];
    links: PageLink[];
    q: string | null;
    filter: MediaFilter | null;
}

export default function Index({ media, links, q, filter }: Props) {
    const filtered = q !== null || filter !== null;
    // The cards whose alt text hasn't been saved.
    const [dirty, setDirty] = useState<ReadonlySet<number>>(() => new Set());
    useUnsavedWarning(dirty.size > 0);

    const onDirtyChange = useCallback((id: number, isDirty: boolean) => {
        setDirty((current) => {
            if (current.has(id) === isDirty) return current;
            const next = new Set(current);
            if (isDirty) next.add(id);
            else next.delete(id);
            return next;
        });
    }, []);

    return (
        <AdminLayout>
            <h1 className="text-2xl font-semibold tracking-tight">Media</h1>
            <UploadForm />
            <Search
                // Clearing keeps this page mounted, so the key resets the fields to what the address holds.
                key={`${q ?? ''}&${filter ?? ''}`}
                q={q}
                filter={filter}
                offersClear={filtered && (media.length > 0 || links.length > 0)}
            />
            {media.length === 0 ? (
                <p className="mt-6 text-muted">
                    {links.length > 0 ? (
                        'There is nothing on this page.'
                    ) : filtered ? (
                        <>
                            {noMatch(q, filter)}{' '}
                            <Link href="/admin/media" className="text-ink underline underline-offset-4">
                                Clear {q === null ? 'filter' : filter === null ? 'search' : 'search and filter'}
                            </Link>
                        </>
                    ) : (
                        'No images yet. Upload one above.'
                    )}
                </p>
            ) : (
                <ul className="mt-6 grid gap-4 sm:grid-cols-2 md:grid-cols-3">
                    {media.map((item) => (
                        <MediaCard key={item.id} item={item} onDirtyChange={onDirtyChange} />
                    ))}
                </ul>
            )}
            <Pagination links={links} />
        </AdminLayout>
    );
}

function noMatch(q: string | null, filter: MediaFilter | null) {
    const kind = filter === null ? 'images' : 'images that need alt text';

    return q === null ? `No ${kind}.` : `No ${kind} match “${q}”.`;
}

const control =
    'rounded-full border border-line bg-surface px-3 py-2 text-sm transition duration-200 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent';

interface SearchProps {
    q: string | null;
    filter: MediaFilter | null;
    /** Whether the form carries the link back to the whole library, which an empty result has itself. */
    offersClear: boolean;
}

/** Searches by visiting the library's address with the search and filter in it, from page one. */
function Search({ q, filter, offersClear }: SearchProps) {
    const id = useId();
    const [text, setText] = useState(q ?? '');
    const [needsAlt, setNeedsAlt] = useState(filter === 'no-alt');

    return (
        <search>
            <form
                className="mt-6 flex flex-wrap items-end gap-3"
                onSubmit={(event) => {
                    event.preventDefault();
                    router.get('/admin/media', {
                        q: text.trim() || undefined,
                        filter: needsAlt ? 'no-alt' : undefined,
                    });
                }}
            >
                <div className="flex min-w-48 flex-1 flex-col gap-1">
                    <label htmlFor={`${id}q`} className="text-sm font-medium">
                        Search by alt text or file name
                    </label>
                    <input
                        id={`${id}q`}
                        type="search"
                        maxLength={255}
                        value={text}
                        onChange={(event) => setText(event.target.value)}
                        className={control}
                    />
                </div>
                <label htmlFor={`${id}no-alt`} className="flex items-center gap-2 py-2 text-sm">
                    <input
                        id={`${id}no-alt`}
                        type="checkbox"
                        checked={needsAlt}
                        onChange={(event) => setNeedsAlt(event.target.checked)}
                        className="size-4 accent-accent"
                    />
                    Needs alt text
                </label>
                <button type="submit" className={`${control} font-medium hover:bg-sunk`}>
                    Search
                </button>
                {offersClear && (
                    <Link href="/admin/media" className="py-2 text-sm underline underline-offset-4">
                        Clear
                    </Link>
                )}
            </form>
        </search>
    );
}

function UploadForm() {
    const upload = useMediaUpload('/admin/media', reloadLibrary);

    return (
        <form
            onSubmit={(event) => {
                event.preventDefault();
                upload.upload();
            }}
            noValidate
            aria-label="Upload an image"
            className="mt-6 space-y-4 rounded-lg border border-line bg-surface p-4"
        >
            <UploadFields id="upload" fileLabel="Image" state={upload} buttonType="submit" />
        </form>
    );
}

interface MediaCardProps {
    item: MediaItem;
    /** Told whether the card holds changes that haven't been saved. */
    onDirtyChange: (id: number, dirty: boolean) => void;
}

function MediaCard({ item, onDirtyChange }: MediaCardProps) {
    const form = useHttp<{ alt: string; decorative: boolean }, MediaItem>({
        alt: item.alt ?? '',
        decorative: item.decorative,
    });
    const [outcome, setOutcome] = useState<'saved' | 'failed' | null>(null);
    const id = `media-${item.id}`;

    useEffect(() => {
        onDirtyChange(item.id, form.isDirty);
    }, [item.id, form.isDirty, onDirtyChange]);
    // A card that leaves the page, deleted or paged away, holds nothing to lose.
    useEffect(() => () => onDirtyChange(item.id, false), [item.id, onDirtyChange]);

    function submit(event: FormEvent) {
        event.preventDefault();
        setOutcome(null);

        form.patch(`/admin/media/${item.id}`, {
            // The server trims the text and drops it from a decorative image.
            onSuccess: (saved) => {
                const stored = { alt: saved.alt ?? '', decorative: saved.decorative };
                form.setData(stored);
                form.setDefaults(stored);
                setOutcome('saved');
                reloadLibrary();
            },
            onHttpException: () => setOutcome('failed'),
            onNetworkError: () => setOutcome('failed'),
            // The callbacks above already show what went wrong.
        }).catch(() => {});
    }

    return (
        <li className="flex min-w-0 flex-col overflow-hidden rounded-lg border border-line bg-surface">
            <a href={item.url} target="_blank" rel="noreferrer" className="block bg-sunk">
                <MediaPreview
                    item={item}
                    sizes="(min-width: 768px) 33vw, (min-width: 640px) 50vw, 100vw"
                    className="aspect-4/3 w-full object-contain"
                />
            </a>
            <form onSubmit={submit} noValidate className="flex grow flex-col gap-3 p-3">
                <p className="text-sm break-words text-muted">
                    {item.originalName && <>{item.originalName} · </>}
                    {item.width} × {item.height} · {formatSize(item.sizeBytes)}
                </p>
                <AltFields
                    id={id}
                    alt={form.data.alt}
                    decorative={form.data.decorative}
                    onAlt={(alt) => {
                        form.setData('alt', alt);
                        setOutcome(null);
                    }}
                    onDecorative={(decorative) => {
                        form.setData('decorative', decorative);
                        setOutcome(null);
                    }}
                    error={form.errors.alt}
                />
                <div className="mt-auto flex items-center gap-3">
                    <button type="submit" disabled={form.processing || !form.isDirty} className={primaryButton}>
                        {form.processing ? 'Saving…' : 'Save'}
                    </button>
                    <output className="text-sm text-muted">
                        {outcome === 'saved' && 'Saved.'}
                        {outcome === 'failed' && <span className="text-danger">Not saved. Try again.</span>}
                    </output>
                    <DeleteImage item={item} />
                </div>
            </form>
        </li>
    );
}

/** An entry that shows an image, as `GET /admin/media/{id}/entries` sends it. */
interface MediaEntry {
    label: string;
    title: string;
    editUrl: string;
    /** Whether only the entry's held edits use the image. */
    held: boolean;
}

/** A button that names the entries losing the image, then deletes it once confirmed. */
function DeleteImage({ item }: { item: MediaItem }) {
    const dialog = useRef<HTMLDialogElement>(null);
    const usage = useHttp<Record<string, never>, MediaEntry[]>({});
    const [entries, setEntries] = useState<MediaEntry[] | null>(null);
    const [failure, setFailure] = useState<string | null>(null);
    const [deleting, setDeleting] = useState(false);
    const url = `/admin/media/${item.id}`;
    const headingId = `media-${item.id}-delete`;

    function open() {
        setEntries(null);
        setFailure(null);
        dialog.current?.showModal();

        const failed = () => setFailure('Could not check which entries use this image. Close this and try again.');
        usage
            .get(`${url}/entries`, {
                onSuccess: setEntries,
                onHttpException: failed,
                onNetworkError: failed,
            })
            // The callbacks above already show what went wrong.
            .catch(() => {});
    }

    function destroy() {
        setFailure(null);
        const failed = () => {
            setFailure('The image was not deleted. Reload the page and try again.');
            // Keeps Inertia from covering the page with the error response.
            return false;
        };

        router.delete(url, {
            ...keepsForm,
            // Keeps the alt text being typed in other cards.
            preserveState: true,
            preserveScroll: true,
            onStart: () => setDeleting(true),
            onFinish: () => setDeleting(false),
            onHttpException: failed,
            onNetworkError: failed,
        });
    }

    return (
        <>
            <button
                type="button"
                onClick={open}
                aria-label={`Delete ${mediaDescription(item)}`}
                className="ml-auto rounded-md px-2 py-2 text-sm font-medium text-danger hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-danger"
            >
                Delete
            </button>
            <dialog
                ref={dialog}
                aria-labelledby={headingId}
                className="m-auto w-[min(28rem,calc(100%-2rem))] rounded-lg border border-line bg-surface p-5 text-ink shadow-xl backdrop:bg-ink/40"
            >
                <h2 id={headingId} className="text-lg font-semibold">
                    Delete this image?
                </h2>
                <MediaPreview
                    item={item}
                    sizes="10rem"
                    className="mt-3 h-auto max-h-32 w-auto max-w-full rounded-md bg-sunk"
                />
                <div aria-live="polite" className="mt-3 text-sm">
                    {entries === null && !failure && <p className="text-muted">Checking which entries use it…</p>}
                    {entries?.length === 0 && <p>No entry uses it. The file is removed for good.</p>}
                    {entries !== null && entries.length > 0 && (
                        <>
                            <p>These entries lose the image. Everything else in them stays.</p>
                            <ul className="mt-2 max-h-48 list-disc space-y-1 overflow-y-auto pl-5">
                                {entries.map((entry) => (
                                    <li key={entry.editUrl} className="break-words">
                                        {entry.label}:{' '}
                                        <Link href={entry.editUrl} className="underline">
                                            {entry.title}
                                        </Link>
                                        {entry.held && ' (only in edits not published)'}
                                    </li>
                                ))}
                            </ul>
                        </>
                    )}
                    {failure && <p className="mt-2 text-danger">{failure}</p>}
                </div>
                <div className="mt-5 flex justify-end gap-3">
                    <button
                        type="button"
                        onClick={() => dialog.current?.close()}
                        className="rounded-full border border-line px-4 py-2 text-sm font-medium hover:bg-sunk transition duration-200 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
                    >
                        Cancel
                    </button>
                    <button
                        type="button"
                        onClick={destroy}
                        disabled={entries === null || deleting}
                        className="rounded-full bg-danger px-4 py-2 text-sm font-medium text-accent-fg hover:brightness-110 transition duration-200 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-danger disabled:opacity-60"
                    >
                        {deleting ? 'Deleting…' : 'Delete image'}
                    </button>
                </div>
            </dialog>
        </>
    );
}
