import { useEffect } from 'react';

import {
    AltFields,
    primaryButton,
    tooLargeMessage,
    useMediaUpload,
    type MediaItem,
} from '@/components/admin/MediaUpload';
import { resizedNotice } from '@/components/admin/shrinkPhoto';
import FieldError from '@/components/fields/FieldError';

interface Props {
    /** Prefix that keeps the inputs' ids apart from those of other fields on the page. */
    id: string;
    libraryUrl: string;
    file: File;
    /** How many more files wait behind this one. */
    remaining: number;
    onUploaded: (item: MediaItem) => void;
    onCancel: () => void;
}

/** Asks for the alt text of an image file pasted or dropped into the text, then uploads it to the library. */
export default function PastedImageUpload({ id, libraryUrl, file, remaining, onUploaded, onCancel }: Props) {
    // Keyed per pasted file by the editor, so the hook prepares each file once.
    const { form, outcome, upload, preparing, resized } = useMediaUpload(libraryUrl, onUploaded, file);
    const fileError = form.errors.file ?? tooLargeMessage(outcome);
    const described = form.data.decorative || form.data.alt.trim() !== '';

    useEffect(() => {
        document.getElementById(`${id}-alt`)?.focus();
    }, [id]);

    function submit() {
        if (described) upload();
    }

    function cancel() {
        // An upload still on its way must not insert the image afterwards.
        form.cancel();
        onCancel();
    }

    return (
        // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- handles keys from its inputs: a nested <form> would submit the entry's form
        <fieldset
            className="space-y-3 border-b border-zinc-200 p-3"
            onKeyDown={(event) => {
                if (event.key === 'Escape') cancel();
                if (event.key === 'Enter' && event.target instanceof HTMLInputElement) {
                    event.preventDefault();
                    submit();
                }
            }}
        >
            <legend className="sr-only">Upload the pasted image</legend>
            <p className="text-sm">
                Upload <span className="font-medium">{file.name || 'the pasted image'}</span> to the library
                {remaining > 0 && ` (${remaining} more after this one)`}. Describe it, or mark it decorative.
            </p>
            <FieldError name={`${id}-file`} error={fileError} />
            {resized && <p className="text-sm text-zinc-600">{resizedNotice(resized)}</p>}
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
                    type="button"
                    onClick={submit}
                    disabled={form.processing || preparing || !form.data.file || !described}
                    className={primaryButton}
                >
                    {preparing ? 'Preparing…' : form.processing ? 'Uploading…' : 'Upload and insert'}
                </button>
                <button
                    type="button"
                    onClick={cancel}
                    className="rounded px-3 py-2 text-sm text-zinc-600 hover:bg-zinc-100"
                >
                    Cancel
                </button>
                <output className="text-sm text-red-700">
                    {outcome === 'failed' && 'The upload failed. Reload the page and try again.'}
                </output>
            </div>
        </fieldset>
    );
}
