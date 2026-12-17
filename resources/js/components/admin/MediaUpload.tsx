import { useHttp } from '@inertiajs/react';
import { useRef, useState } from 'react';

import FieldError, { errorId } from '@/components/fields/FieldError';
import { inputClass } from '@/components/fields/types';

/** A library file, as `GET` and `POST /admin/media` send it. */
export interface MediaItem {
    id: number;
    /** The original file. */
    url: string;
    /** The smallest copy, or the original while there are no copies. */
    previewUrl: string;
    /** The copies with their widths, without the original. `null` while there are none. */
    previewSrcset: string | null;
    mime: string;
    sizeBytes: number;
    width: number;
    height: number;
    alt: string | null;
    decorative: boolean;
    /** The name of the uploaded file. `null` for images uploaded before it was kept. */
    originalName: string | null;
}

/** The image types the library accepts, as the upload field's `accept` lists them. */
export const ACCEPTED_IMAGE_TYPES = ['image/jpeg', 'image/png', 'image/gif', 'image/webp', 'image/bmp'];

export const primaryButton =
    'rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900 disabled:opacity-60';

export function mediaDescription(item: MediaItem) {
    return item.alt ?? (item.decorative ? 'Decorative image' : 'Image without alt text');
}

/**
 * The state of one upload form, which posts to `url` and hands the stored file to `onUploaded`.
 * `file` starts it with a file already chosen, such as one pasted into body text.
 */
export function useMediaUpload(url: string, onUploaded: (item: MediaItem) => void, file: File | null = null) {
    const form = useHttp<{ file: File | null; alt: string; decorative: boolean }, MediaItem>({
        file,
        alt: '',
        decorative: false,
    });
    // A file input can't be cleared through its value.
    const fileInput = useRef<HTMLInputElement>(null);
    const [outcome, setOutcome] = useState<'uploaded' | 'too-large' | 'failed' | null>(null);

    function upload() {
        if (form.processing || !form.data.file) return;
        setOutcome(null);

        form.post(url, {
            onSuccess: (item) => {
                form.reset();
                if (fileInput.current) fileInput.current.value = '';
                setOutcome('uploaded');
                onUploaded(item);
            },
            onHttpException: (response) => setOutcome(response.status === 413 ? 'too-large' : 'failed'),
            onNetworkError: () => setOutcome('failed'),
            // The callbacks above already show what went wrong.
        }).catch(() => {});
    }

    return { form, fileInput, outcome, setOutcome, upload };
}

interface UploadFieldsProps {
    /** Prefix that keeps the inputs' ids apart from those of other forms on the page. */
    id: string;
    fileLabel: string;
    state: ReturnType<typeof useMediaUpload>;
    /** `button` where the fields sit inside another form, which must not submit. */
    buttonType: 'submit' | 'button';
}

export function UploadFields({ id, fileLabel, state, buttonType }: UploadFieldsProps) {
    const { form, fileInput, outcome, setOutcome, upload } = state;
    const fileId = `${id}-file`;
    const fileError =
        form.errors.file ?? (outcome === 'too-large' ? 'The file is too large. The limit is 10 MB.' : undefined);

    return (
        <>
            <div>
                <label htmlFor={fileId} className="block text-sm font-medium">
                    {fileLabel}
                </label>
                <input
                    id={fileId}
                    ref={fileInput}
                    type="file"
                    accept={ACCEPTED_IMAGE_TYPES.join(',')}
                    onChange={(event) => {
                        form.setData('file', event.target.files?.[0] ?? null);
                        form.clearErrors('file');
                        setOutcome(null);
                    }}
                    aria-invalid={fileError ? true : undefined}
                    aria-describedby={[fileError ? errorId(fileId) : '', `${fileId}-hint`].join(' ').trim()}
                    className="mt-1 block w-full text-sm file:mr-3 file:rounded-md file:border file:border-zinc-300 file:bg-white file:px-3 file:py-1.5 file:font-medium hover:file:bg-zinc-100"
                />
                <p id={`${fileId}-hint`} className="mt-1 text-sm text-zinc-500">
                    JPEG, PNG, GIF, WebP or BMP, up to 10 MB. HEIC isn’t supported; export it as JPEG.
                </p>
                <FieldError name={fileId} error={fileError} />
            </div>
            <AltFields
                id={id}
                alt={form.data.alt}
                decorative={form.data.decorative}
                onAlt={(alt) => form.setData('alt', alt)}
                onDecorative={(decorative) => form.setData('decorative', decorative)}
                error={form.errors.alt}
            />
            <div className="flex flex-wrap items-center gap-3">
                <button
                    type={buttonType}
                    onClick={buttonType === 'button' ? upload : undefined}
                    disabled={form.processing || !form.data.file}
                    className={primaryButton}
                >
                    {form.processing ? 'Uploading…' : 'Upload'}
                </button>
                <output className="text-sm text-zinc-600">
                    {outcome === 'uploaded' && 'Image uploaded.'}
                    {outcome === 'failed' && (
                        <span className="text-red-700">The upload failed. Reload the page and try again.</span>
                    )}
                </output>
            </div>
        </>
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

export function AltFields({ id, alt, decorative, onAlt, onDecorative, error }: AltFieldsProps) {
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

interface MediaPreviewProps {
    item: MediaItem;
    /** How wide the image is drawn, for the browser to pick a copy. Without it, only the smallest copy loads. */
    sizes?: string;
    className?: string;
}

/** The image as one of its small copies, so that a list of them never loads the originals. */
export function MediaPreview({ item, sizes, className }: MediaPreviewProps) {
    return (
        <img
            src={item.previewUrl}
            srcSet={sizes ? (item.previewSrcset ?? undefined) : undefined}
            sizes={sizes && item.previewSrcset ? sizes : undefined}
            alt={mediaDescription(item)}
            width={item.width}
            height={item.height}
            loading="lazy"
            decoding="async"
            className={className}
        />
    );
}
