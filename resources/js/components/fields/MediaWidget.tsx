import { useEffect, useId, useRef, useState, type KeyboardEvent } from 'react';

import {
    mediaDescription,
    MediaPreview,
    UploadFields,
    useMediaUpload,
    type MediaItem,
} from '@/components/admin/MediaUpload';

import FieldError, { errorId } from './FieldError';
import type { WidgetProps } from './types';

const button =
    'rounded-full border border-line bg-surface px-3 py-2 text-sm font-medium hover:bg-sunk transition duration-200 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent aria-disabled:cursor-not-allowed aria-disabled:opacity-40 aria-disabled:hover:bg-pop';

/** A page of the library, as `GET /admin/media` sends it to a picker. */
interface LibraryPage {
    media: MediaItem[];
    currentPage: number;
    lastPage: number;
}

async function fetchJson<T>(url: string, signal: AbortSignal): Promise<T> {
    const response = await fetch(url, { headers: { Accept: 'application/json' }, signal });
    if (!response.ok) throw new Error(`Media request failed with ${response.status}`);

    return (await response.json()) as T;
}

/**
 * One page of the media library, read only while `open`, newest first. `search` starts again from
 * the first page, and `reload` reads the page again, as after an upload.
 */
export function useMediaLibrary(url: string, open: boolean) {
    const [q, setQ] = useState('');
    const [page, setPage] = useState(1);
    const [read, setRead] = useState(0);
    const [found, setFound] = useState<LibraryPage | null>(null);
    const [failed, setFailed] = useState(false);

    useEffect(() => {
        if (!open) return;
        const controller = new AbortController();
        const query = new URLSearchParams({ page: String(page) });
        if (q) query.set('q', q);
        fetchJson<LibraryPage>(`${url}?${query.toString()}`, controller.signal)
            .then((next) => {
                setFound(next);
                setFailed(false);
            })
            .catch(() => !controller.signal.aborted && setFailed(true));
        return () => controller.abort();
    }, [url, open, q, page, read]);

    return {
        q,
        items: found?.media ?? null,
        currentPage: found?.currentPage ?? page,
        lastPage: found?.lastPage ?? 1,
        failed,
        search(next: string) {
            setQ(next.trim());
            setPage(1);
        },
        goTo: setPage,
        reload() {
            setRead((count) => count + 1);
        },
    };
}

/**
 * The chosen image, kept apart from the library's pages so that it stays shown while they change.
 * An id that arrives without its file is read once from `GET {url}/{id}`.
 */
export function useChosenMedia(url: string, value: number | null) {
    const [chosen, setChosen] = useState<MediaItem | null>(null);
    const [failed, setFailed] = useState<number | null>(null);
    const known = chosen !== null && chosen.id === value;

    useEffect(() => {
        if (value === null || known) return;
        const controller = new AbortController();
        fetchJson<MediaItem>(`${url}/${value}`, controller.signal)
            .then((item) => {
                setChosen(item);
                setFailed(null);
            })
            .catch(() => !controller.signal.aborted && setFailed(value));
        return () => controller.abort();
    }, [url, value, known]);

    return { item: known ? chosen : null, failed: failed !== null && failed === value, choose: setChosen };
}

interface ImagePickerProps {
    name: string;
    label: string;
    libraryUrl: string;
    value: number | null;
    onChange: (value: number | null) => void;
    error: string | undefined;
    open: boolean;
    onOpenChange: (open: boolean) => void;
}

/** The chosen image with its buttons, and the panel that picks from the library or uploads into it. */
export function ImagePicker({ name, label, libraryUrl, value, onChange, error, open, onOpenChange }: ImagePickerProps) {
    const toggle = useRef<HTMLButtonElement>(null);
    const library = useMediaLibrary(libraryUrl, open);
    const chosen = useChosenMedia(libraryUrl, value);
    const { items, failed } = library;
    const selected = chosen.item;
    const searchId = useId();
    const [text, setText] = useState('');

    function close() {
        onOpenChange(false);
        toggle.current?.focus();
    }

    function pick(item: MediaItem) {
        chosen.choose(item);
        onChange(item.id);
        close();
    }

    const upload = useMediaUpload(libraryUrl, (item) => {
        library.reload();
        pick(item);
    });

    function search() {
        library.search(text);
    }

    function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
        if (event.key === 'Escape') {
            event.preventDefault();
            close();
        } else if (event.key === 'Enter' && event.target instanceof HTMLInputElement && event.target.type !== 'file') {
            // Otherwise Enter would submit the entry's form.
            event.preventDefault();
            if (event.target.id === searchId) search();
            else upload.upload();
        }
    }

    const panelId = `${name}-library`;

    return (
        <fieldset aria-describedby={error ? errorId(name) : undefined}>
            <legend className="text-sm font-medium">{label}</legend>
            {value !== null && (
                <div className="mt-1">
                    {selected ? (
                        <figure className="max-w-xs">
                            <MediaPreview
                                item={selected}
                                sizes="20rem"
                                className="block h-auto max-h-48 w-auto max-w-full rounded-md border border-line"
                            />
                            <figcaption className="mt-1 text-sm break-words text-muted">
                                {mediaDescription(selected)} · {selected.width} × {selected.height}
                            </figcaption>
                        </figure>
                    ) : (
                        <p className="text-sm text-muted">{chosen.failed ? `Image ${value}` : 'Loading image…'}</p>
                    )}
                </div>
            )}
            <div className={`${value === null ? 'mt-1' : 'mt-2'} flex flex-wrap gap-2`}>
                <button
                    ref={toggle}
                    id={name}
                    type="button"
                    aria-expanded={open}
                    aria-controls={panelId}
                    onClick={() => {
                        upload.setOutcome(null);
                        onOpenChange(!open);
                    }}
                    className={button}
                >
                    {open ? 'Close library' : value === null ? 'Choose image' : 'Change image'}
                </button>
                {value !== null && (
                    <button
                        type="button"
                        onClick={() => {
                            onChange(null);
                            close();
                        }}
                        className={button}
                    >
                        Clear image
                    </button>
                )}
            </div>
            <FieldError name={name} error={error} />
            {open && failed && (
                <p role="alert" className="mt-1 text-sm text-danger">
                    The media library could not be loaded. Reload the page and try again.
                </p>
            )}
            {open && (
                // Listens for the keys of the controls inside it, and isn't one itself.
                // oxlint-disable-next-line jsx-a11y/no-static-element-interactions
                <div
                    id={panelId}
                    onKeyDown={onKeyDown}
                    className="mt-2 space-y-4 rounded-lg border border-line bg-surface p-4"
                >
                    <search className="flex flex-wrap items-end gap-2">
                        <div className="flex min-w-40 flex-1 flex-col gap-1">
                            <label htmlFor={searchId} className="text-sm font-medium">
                                Search by alt text or file name
                            </label>
                            <input
                                id={searchId}
                                type="search"
                                maxLength={255}
                                value={text}
                                onChange={(event) => setText(event.target.value)}
                                className="rounded-full border border-line bg-surface px-3 py-2 text-sm transition duration-200 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
                            />
                        </div>
                        <button type="button" onClick={search} className={button}>
                            Search
                        </button>
                    </search>
                    {items === null ? (
                        !failed && <p className="text-sm text-muted">Loading the library…</p>
                    ) : items.length === 0 ? (
                        <p className="text-sm text-muted">
                            {library.q ? `No images match “${library.q}”.` : 'No images yet. Upload one below.'}
                        </p>
                    ) : (
                        <ul className="grid max-h-96 grid-cols-2 gap-2 overflow-auto p-1 sm:grid-cols-4">
                            {items.map((item) => (
                                <li key={item.id}>
                                    <button
                                        type="button"
                                        aria-pressed={item.id === value}
                                        onClick={() => pick(item)}
                                        className="block w-full overflow-hidden rounded-md border border-line bg-sunk text-left hover:border-accent focus-visible:outline-2 focus-visible:outline-accent aria-pressed:border-accent aria-pressed:ring-2 aria-pressed:ring-accent"
                                    >
                                        {/* No srcset: on a high-density phone each tile would pick a larger copy. */}
                                        <MediaPreview item={item} className="aspect-4/3 h-auto w-full object-contain" />
                                        <span className="block truncate bg-surface px-2 py-1 text-xs text-muted">
                                            {item.alt || item.originalName || `${item.width} × ${item.height}`}
                                        </span>
                                    </button>
                                </li>
                            ))}
                        </ul>
                    )}
                    {items !== null && (library.lastPage > 1 || library.currentPage > 1) && (
                        <nav aria-label="Library pages" className="flex flex-wrap items-center gap-2">
                            {/* aria-disabled, not disabled, so focus stays on the button at the first or last page. */}
                            <button
                                type="button"
                                aria-disabled={library.currentPage <= 1}
                                onClick={() => {
                                    if (library.currentPage > 1) library.goTo(library.currentPage - 1);
                                }}
                                className={button}
                            >
                                Previous
                            </button>
                            <button
                                type="button"
                                aria-disabled={library.currentPage >= library.lastPage}
                                onClick={() => {
                                    if (library.currentPage < library.lastPage) library.goTo(library.currentPage + 1);
                                }}
                                className={button}
                            >
                                Next
                            </button>
                            <p aria-live="polite" className="text-sm text-muted">
                                Page {library.currentPage} of {library.lastPage}
                            </p>
                        </nav>
                    )}
                    <div className="space-y-4 border-t border-line pt-4">
                        <UploadFields
                            id={`${name}-upload`}
                            fileLabel="New image file"
                            state={upload}
                            buttonType="button"
                        />
                    </div>
                </div>
            )}
        </fieldset>
    );
}

/** Picks an image from the media library, or uploads one into it, and stores its id. */
export default function MediaWidget({ schema, value, onChange, error }: WidgetProps<'media'>) {
    const { name, label, config } = schema;
    const selectedId = typeof value === 'number' ? value : null;
    const [open, setOpen] = useState(false);

    return (
        <ImagePicker
            name={name}
            label={label}
            libraryUrl={config.libraryUrl}
            value={selectedId}
            onChange={onChange}
            error={error}
            open={open}
            onOpenChange={setOpen}
        />
    );
}
