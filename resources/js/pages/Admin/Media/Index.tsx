import { router, useHttp } from '@inertiajs/react';
import { useRef, useState, type FormEvent } from 'react';

import FieldError, { errorId } from '@/components/fields/FieldError';
import { inputClass } from '@/components/fields/types';
import AdminLayout from '@/layouts/AdminLayout';

interface MediaItem {
    id: number;
    url: string;
    mime: string;
    sizeBytes: number;
    width: number;
    height: number;
    alt: string | null;
    decorative: boolean;
}

const primaryButton =
    'rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900 disabled:opacity-60';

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
    const form = useHttp<{ file: File | null; alt: string; decorative: boolean }, MediaItem>({
        file: null,
        alt: '',
        decorative: false,
    });
    // A file input can't be cleared through its value.
    const fileInput = useRef<HTMLInputElement>(null);
    const [outcome, setOutcome] = useState<'uploaded' | 'too-large' | 'failed' | null>(null);

    function submit(event: FormEvent) {
        event.preventDefault();
        setOutcome(null);

        form.post('/admin/media', {
            onSuccess: () => {
                form.reset();
                if (fileInput.current) fileInput.current.value = '';
                setOutcome('uploaded');
                reloadLibrary();
            },
            onHttpException: (response) => setOutcome(response.status === 413 ? 'too-large' : 'failed'),
            onNetworkError: () => setOutcome('failed'),
            // The callbacks above already show what went wrong.
        }).catch(() => {});
    }

    const fileError =
        form.errors.file ?? (outcome === 'too-large' ? 'The file is too large. The limit is 10 MB.' : undefined);

    return (
        <form
            onSubmit={submit}
            noValidate
            aria-label="Upload an image"
            className="mt-6 space-y-4 rounded-lg border border-zinc-200 bg-white p-4"
        >
            <div>
                <label htmlFor="file" className="block text-sm font-medium">
                    Image
                </label>
                <input
                    id="file"
                    ref={fileInput}
                    type="file"
                    accept="image/jpeg,image/png,image/gif,image/webp,image/bmp"
                    onChange={(event) => {
                        form.setData('file', event.target.files?.[0] ?? null);
                        form.clearErrors('file');
                        setOutcome(null);
                    }}
                    aria-invalid={fileError ? true : undefined}
                    aria-describedby={[fileError ? errorId('file') : '', 'file-hint'].join(' ').trim()}
                    className="mt-1 block w-full text-sm file:mr-3 file:rounded-md file:border file:border-zinc-300 file:bg-white file:px-3 file:py-1.5 file:font-medium hover:file:bg-zinc-100"
                />
                <p id="file-hint" className="mt-1 text-sm text-zinc-500">
                    JPEG, PNG, GIF, WebP or BMP, up to 10 MB.
                </p>
                <FieldError name="file" error={fileError} />
            </div>
            <AltFields
                id="upload"
                alt={form.data.alt}
                decorative={form.data.decorative}
                onAlt={(alt) => form.setData('alt', alt)}
                onDecorative={(decorative) => form.setData('decorative', decorative)}
                error={form.errors.alt}
            />
            <div className="flex flex-wrap items-center gap-3">
                <button type="submit" disabled={form.processing || !form.data.file} className={primaryButton}>
                    {form.processing ? 'Uploading…' : 'Upload'}
                </button>
                <output className="text-sm text-zinc-600">
                    {outcome === 'uploaded' && 'Image uploaded.'}
                    {outcome === 'failed' && (
                        <span className="text-red-700">The upload failed. Reload the page and try again.</span>
                    )}
                </output>
            </div>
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
                    alt={item.alt ?? (item.decorative ? 'Decorative image' : 'Image without alt text')}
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
                </div>
            </form>
        </li>
    );
}

interface AltFieldsProps {
    /** Prefix that keeps the two inputs' ids apart from those of other forms on the page. */
    id: string;
    alt: string;
    decorative: boolean;
    onAlt: (alt: string) => void;
    onDecorative: (decorative: boolean) => void;
    error: string | undefined;
}

function AltFields({ id, alt, decorative, onAlt, onDecorative, error }: AltFieldsProps) {
    const name = `${id}-alt`;

    return (
        <div>
            <label htmlFor={name} className="block text-sm font-medium">
                Alt text
            </label>
            <input
                id={name}
                type="text"
                value={decorative ? '' : alt}
                maxLength={500}
                disabled={decorative}
                placeholder={decorative ? 'Not needed' : 'Describe the image'}
                onChange={(event) => onAlt(event.target.value)}
                aria-invalid={error ? true : undefined}
                aria-describedby={error ? errorId(name) : undefined}
                className={`${inputClass} mt-1`}
            />
            <FieldError name={name} error={error} />
            <label htmlFor={`${id}-decorative`} className="mt-2 flex items-center gap-2 text-sm">
                <input
                    id={`${id}-decorative`}
                    type="checkbox"
                    checked={decorative}
                    onChange={(event) => onDecorative(event.target.checked)}
                    className="size-4 accent-zinc-900"
                />
                Decorative (screen readers skip it)
            </label>
        </div>
    );
}
