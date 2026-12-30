import { useHttp } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { resizedNotice, shrinkPhoto, type Prepared } from '@/components/admin/shrinkPhoto';
import FieldError, { errorId } from '@/components/fields/FieldError';
import { inputClass } from '@/components/fields/types';

import { uploadAccept } from './imageTypes';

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

export const primaryButton =
    'rounded-full bg-accent px-4 py-2 text-sm font-medium text-accent-fg hover:brightness-110 transition duration-200 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent disabled:opacity-60';

export function mediaDescription(item: MediaItem) {
    return item.alt ?? (item.decorative ? 'Decorative image' : 'Image without alt text');
}

/** The error shown for a file that the server, or the browser after shrinking it, found too large. */
export function tooLargeMessage(outcome: string | null) {
    if (outcome === 'too-large') return 'The file is too large. The limit is 10 MB.';
    if (outcome === 'still-too-large')
        return 'The photo is still over 10 MB after making it smaller. The limit is 10 MB.';
    return undefined;
}

/**
 * The state of one upload form, which posts to `url` and hands the stored file to `onUploaded`.
 * `file` starts it with a file already chosen, such as one pasted into body text.
 * A chosen photo over the server's limits is made smaller first (`shrinkPhoto`).
 */
export function useMediaUpload(url: string, onUploaded: (item: MediaItem) => void, file: File | null = null) {
    const form = useHttp<{ file: File | null; alt: string; decorative: boolean }, MediaItem>({
        file: null,
        alt: '',
        decorative: false,
    });
    // A file input can't be cleared through its value.
    const fileInput = useRef<HTMLInputElement>(null);
    const [outcome, setOutcome] = useState<'uploaded' | 'too-large' | 'still-too-large' | 'failed' | null>(null);
    const [preparing, setPreparing] = useState(false);
    // Stays beside "Image uploaded." until another file is chosen.
    const [resized, setResized] = useState<Prepared['resized']>(null);
    // A file chosen while an earlier one is still being prepared wins.
    const latest = useRef(0);

    async function choose(chosen: File | null) {
        const turn = ++latest.current;
        form.setData('file', null);
        form.clearErrors('file');
        setOutcome(null);
        setResized(null);
        setPreparing(chosen !== null);
        if (!chosen) return;

        const prepared = await shrinkPhoto(chosen);
        if (turn !== latest.current) return;
        setPreparing(false);
        if (prepared === 'too-large') {
            setOutcome('still-too-large');
        } else {
            form.setData('file', prepared.file);
            setResized(prepared.resized);
        }
    }

    useEffect(() => {
        // oxlint-disable-next-line react/set-state-in-effect -- choosing the starting file is async work that has to begin after mount
        if (file) void choose(file);
        // oxlint-disable-next-line react-hooks/exhaustive-deps -- only the file the form starts with; later ones come through `choose`
    }, []);

    function upload() {
        if (form.processing || preparing || !form.data.file) return;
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

    return { form, fileInput, outcome, setOutcome, upload, choose, preparing, resized };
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
    const { form, fileInput, outcome, upload, choose, preparing, resized } = state;
    const fileId = `${id}-file`;
    const fileError = form.errors.file ?? tooLargeMessage(outcome);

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
                    accept={uploadAccept()}
                    onChange={(event) => void choose(event.target.files?.[0] ?? null)}
                    aria-invalid={fileError ? true : undefined}
                    aria-describedby={[fileError ? errorId(fileId) : '', `${fileId}-hint`].join(' ').trim()}
                    className="mt-1 block w-full text-sm file:mr-3 file:rounded-md file:border file:border-line file:bg-surface file:px-3 file:py-1.5 file:font-medium hover:file:bg-sunk"
                />
                <p id={`${fileId}-hint`} className="mt-1 text-sm text-muted">
                    JPEG, PNG, GIF, WebP, BMP or HEIC, up to 10 MB. Larger JPEG, PNG and WebP photos are made smaller
                    before upload. HEIC photos are saved as JPEG.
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
                    disabled={form.processing || preparing || !form.data.file}
                    className={primaryButton}
                >
                    {preparing ? 'Preparing…' : form.processing ? 'Uploading…' : 'Upload'}
                </button>
                <output className="text-sm text-muted">
                    {resized && <span className="block">{resizedNotice(resized)}</span>}
                    {outcome === 'uploaded' && 'Image uploaded.'}
                    {outcome === 'failed' && (
                        <span className="text-danger">The upload failed. Reload the page and try again.</span>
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
                    className="size-4 accent-accent"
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
