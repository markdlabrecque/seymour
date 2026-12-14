import { router, useHttp } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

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
                </div>
            </form>
        </li>
    );
}
