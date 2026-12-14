import { Link, router, useHttp } from '@inertiajs/react';
import { useRef, useState, type FormEvent } from 'react';

import {
    AltFields,
    mediaDescription,
    primaryButton,
    UploadFields,
    useMediaUpload,
    type MediaItem,
} from '@/components/admin/MediaUpload';
import AdminLayout from '@/layouts/AdminLayout';

const sizeFormat = new Intl.NumberFormat('en', { maximumFractionDigits: 1 });

function formatSize(bytes: number) {
    return bytes < 1024 * 1024
        ? `${sizeFormat.format(Math.max(1, Math.round(bytes / 1024)))} KB`
        : `${sizeFormat.format(bytes / (1024 * 1024))} MB`;
}

function reloadLibrary() {
    router.reload({ only: ['media'] });
}

export default function Index({ media }: { media: MediaItem[] }) {
    return (
        <AdminLayout>
            <h1 className="text-2xl font-semibold tracking-tight">Media</h1>
            <UploadForm />
            {media.length === 0 ? (
                <p className="mt-6 text-zinc-600">No images yet. Upload one above.</p>
            ) : (
                <ul className="mt-6 grid gap-4 sm:grid-cols-2 md:grid-cols-3">
                    {media.map((item) => (
                        <MediaCard key={item.id} item={item} />
                    ))}
                </ul>
            )}
        </AdminLayout>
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
            className="mt-6 space-y-4 rounded-lg border border-zinc-200 bg-white p-4"
        >
            <UploadFields id="upload" fileLabel="Image" state={upload} buttonType="submit" />
        </form>
    );
}

function MediaCard({ item }: { item: MediaItem }) {
    const form = useHttp<{ alt: string; decorative: boolean }, MediaItem>({
        alt: item.alt ?? '',
        decorative: item.decorative,
    });
    const [outcome, setOutcome] = useState<'saved' | 'failed' | null>(null);
    const id = `media-${item.id}`;

    function submit(event: FormEvent) {
        event.preventDefault();
        setOutcome(null);

        form.patch(`/admin/media/${item.id}`, {
            // The server trims the text and drops it from a decorative image.
            onSuccess: (saved) => {
                form.setData({ alt: saved.alt ?? '', decorative: saved.decorative });
                setOutcome('saved');
                reloadLibrary();
            },
            onHttpException: () => setOutcome('failed'),
            onNetworkError: () => setOutcome('failed'),
            // The callbacks above already show what went wrong.
        }).catch(() => {});
    }

    return (
        <li className="flex min-w-0 flex-col overflow-hidden rounded-lg border border-zinc-200 bg-white">
            <a href={item.url} target="_blank" rel="noreferrer" className="block bg-zinc-100">
                <img
                    src={item.url}
                    alt={mediaDescription(item)}
                    width={item.width}
                    height={item.height}
                    loading="lazy"
                    className="aspect-4/3 w-full object-contain"
                />
            </a>
            <form onSubmit={submit} noValidate className="flex grow flex-col gap-3 p-3">
                <p className="text-sm text-zinc-500">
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
                    <output className="text-sm text-zinc-600">
                        {outcome === 'saved' && 'Saved.'}
                        {outcome === 'failed' && <span className="text-red-700">Not saved. Try again.</span>}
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
                className="ml-auto rounded-md px-2 py-2 text-sm font-medium text-red-700 hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-red-700"
            >
                Delete
            </button>
            <dialog
                ref={dialog}
                aria-labelledby={headingId}
                className="m-auto w-[min(28rem,calc(100%-2rem))] rounded-lg border border-zinc-200 bg-white p-5 text-zinc-900 shadow-xl backdrop:bg-zinc-900/40"
            >
                <h2 id={headingId} className="text-lg font-semibold">
                    Delete this image?
                </h2>
                <img
                    src={item.url}
                    alt={mediaDescription(item)}
                    loading="lazy"
                    className="mt-3 max-h-32 rounded-md bg-zinc-100"
                />
                <div aria-live="polite" className="mt-3 text-sm">
                    {entries === null && !failure && <p className="text-zinc-600">Checking which entries use it…</p>}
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
                                    </li>
                                ))}
                            </ul>
                        </>
                    )}
                    {failure && <p className="mt-2 text-red-700">{failure}</p>}
                </div>
                <div className="mt-5 flex justify-end gap-3">
                    <button
                        type="button"
                        onClick={() => dialog.current?.close()}
                        className="rounded-md border border-zinc-300 px-4 py-2 text-sm font-medium hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900"
                    >
                        Cancel
                    </button>
                    <button
                        type="button"
                        onClick={destroy}
                        disabled={entries === null || deleting}
                        className="rounded-md bg-red-700 px-4 py-2 text-sm font-medium text-white hover:bg-red-800 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-red-700 disabled:opacity-60"
                    >
                        {deleting ? 'Deleting…' : 'Delete image'}
                    </button>
                </div>
            </dialog>
        </>
    );
}
