import { useEffect, useRef, useState, type KeyboardEvent } from 'react';

import { mediaDescription, UploadFields, useMediaUpload, type MediaItem } from '@/components/admin/MediaUpload';

import FieldError, { errorId } from './FieldError';
import type { WidgetProps } from './types';

const button =
    'rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm font-medium hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900';

async function fetchLibrary(url: string, signal: AbortSignal): Promise<MediaItem[]> {
    const response = await fetch(url, { headers: { Accept: 'application/json' }, signal });
    if (!response.ok) throw new Error(`Media request failed with ${response.status}`);

    return (await response.json()) as MediaItem[];
}

/**
 * The media library, read each time `wants` turns true, which it decides from what has been read
 * so far. `add` puts an upload at the top without another read.
 */
export function useMediaLibrary(url: string, wants: (items: MediaItem[] | null) => boolean) {
    const [items, setItems] = useState<MediaItem[] | null>(null);
    const [failed, setFailed] = useState(false);
    const wanted = wants(items);

    useEffect(() => {
        if (!wanted) return;
        const controller = new AbortController();
        fetchLibrary(url, controller.signal)
            .then((found) => {
                setItems(found);
                setFailed(false);
            })
            .catch(() => !controller.signal.aborted && setFailed(true));
        return () => controller.abort();
    }, [url, wanted]);

    function add(item: MediaItem) {
        setItems((current) => [item, ...(current ?? []).filter((other) => other.id !== item.id)]);
    }

    return { items, failed, add };
}

interface ImagePickerProps {
    name: string;
    label: string;
    libraryUrl: string;
    library: ReturnType<typeof useMediaLibrary>;
    value: number | null;
    onChange: (value: number | null) => void;
    error: string | undefined;
    open: boolean;
    onOpenChange: (open: boolean) => void;
}

/** The chosen image with its buttons, and the panel that picks from the library or uploads into it. */
export function ImagePicker({
    name,
    label,
    libraryUrl,
    library,
    value,
    onChange,
    error,
    open,
    onOpenChange,
}: ImagePickerProps) {
    const toggle = useRef<HTMLButtonElement>(null);
    const { items, failed } = library;
    const selected = items?.find((item) => item.id === value);

    function close() {
        onOpenChange(false);
        toggle.current?.focus();
    }

    function pick(item: MediaItem) {
        onChange(item.id);
        close();
    }

    const upload = useMediaUpload(libraryUrl, (item) => {
        library.add(item);
        pick(item);
    });

    function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
        if (event.key === 'Escape') {
            event.preventDefault();
            close();
        } else if (event.key === 'Enter' && event.target instanceof HTMLInputElement && event.target.type !== 'file') {
            // Otherwise Enter would submit the entry's form.
            event.preventDefault();
            upload.upload();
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
                            <img
                                src={selected.url}
                                alt={mediaDescription(selected)}
                                width={selected.width}
                                height={selected.height}
                                className="block max-h-48 w-auto max-w-full rounded-md border border-zinc-200"
                            />
                            <figcaption className="mt-1 text-sm break-words text-zinc-500">
                                {mediaDescription(selected)} · {selected.width} × {selected.height}
                            </figcaption>
                        </figure>
                    ) : (
                        <p className="text-sm text-zinc-500">{items || failed ? `Image ${value}` : 'Loading image…'}</p>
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
            {failed && (
                <p role="alert" className="mt-1 text-sm text-red-700">
                    The media library could not be loaded. Reload the page and try again.
                </p>
            )}
            {open && (
                // Listens for the keys of the controls inside it, and isn't one itself.
                // oxlint-disable-next-line jsx-a11y/no-static-element-interactions
                <div
                    id={panelId}
                    onKeyDown={onKeyDown}
                    className="mt-2 space-y-4 rounded-lg border border-zinc-200 bg-white p-4"
                >
                    {items === null ? (
                        !failed && <p className="text-sm text-zinc-500">Loading the library…</p>
                    ) : items.length === 0 ? (
                        <p className="text-sm text-zinc-500">No images yet. Upload one below.</p>
                    ) : (
                        <ul className="grid max-h-72 grid-cols-2 gap-2 overflow-auto p-1 sm:grid-cols-4">
                            {items.map((item) => (
                                <li key={item.id}>
                                    <button
                                        type="button"
                                        aria-pressed={item.id === value}
                                        onClick={() => pick(item)}
                                        className="block w-full overflow-hidden rounded-md border border-zinc-200 bg-zinc-100 text-left hover:border-zinc-500 focus-visible:outline-2 focus-visible:outline-zinc-900 aria-pressed:border-zinc-900 aria-pressed:ring-2 aria-pressed:ring-zinc-900"
                                    >
                                        <img
                                            src={item.url}
                                            alt={mediaDescription(item)}
                                            loading="lazy"
                                            className="aspect-4/3 w-full object-contain"
                                        />
                                        <span className="block truncate bg-white px-2 py-1 text-xs text-zinc-600">
                                            {item.width} × {item.height}
                                        </span>
                                    </button>
                                </li>
                            ))}
                        </ul>
                    )}
                    <div className="space-y-4 border-t border-zinc-200 pt-4">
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
    // A stored id arrives without its file, so the library is read for it too.
    const library = useMediaLibrary(
        config.libraryUrl,
        (items) => open || (selectedId !== null && !items?.some((item) => item.id === selectedId)),
    );

    return (
        <ImagePicker
            name={name}
            label={label}
            libraryUrl={config.libraryUrl}
            library={library}
            value={selectedId}
            onChange={onChange}
            error={error}
            open={open}
            onOpenChange={setOpen}
        />
    );
}
