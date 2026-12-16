import { Link, router } from '@inertiajs/react';
import { useId } from 'react';

import type { PublicationStatus } from '@/components/fields/schema';

interface Props {
    /** Where publish and unpublish requests go, such as `/admin/articles/7/publication`. */
    url: string;
    publicUrl: string | null;
    previewUrl: string | null;
    status: PublicationStatus;
    unsaved: boolean;
    saving: boolean;
}

const button =
    'rounded-md px-4 py-2 text-sm font-medium focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900';

// preserveState keeps the form mounted, so unsaved edits survive the visit...
const visit = { preserveScroll: true, preserveState: true };

export default function PublicationControls({ url, publicUrl, previewUrl, status, unsaved, saving }: Props) {
    const reasonId = useId();

    if (status === 'published') {
        return (
            <div className="flex flex-wrap items-center gap-3">
                {publicUrl && (
                    <Link href={publicUrl} className="text-sm text-zinc-700 underline underline-offset-4">
                        View public page
                    </Link>
                )}
                <button
                    type="button"
                    disabled={saving}
                    onClick={() => router.delete(url, visit)}
                    className={`${button} border border-zinc-300 bg-white hover:bg-zinc-100 disabled:opacity-60`}
                >
                    Unpublish
                </button>
            </div>
        );
    }

    // Publishing puts the saved copy live, so it waits until the form matches it. aria-disabled
    // rather than disabled keeps the button focusable, so its reason can still be read...
    const blocked = unsaved || saving;
    const unsavedReason = previewUrl
        ? 'Preview shows the saved copy. Save your changes before publishing.'
        : 'Save your changes before publishing.';

    return (
        <div className="flex flex-col items-start gap-1 sm:items-end">
            <div className="flex items-center gap-3">
                {/* A plain link: a new tab keeps the form, and its unsaved changes, in this one. */}
                {previewUrl && (
                    <a
                        href={previewUrl}
                        target="_blank"
                        rel="noreferrer"
                        className="text-sm text-zinc-700 underline underline-offset-4"
                    >
                        Preview<span className="sr-only"> (opens in a new tab)</span>
                    </a>
                )}
                <button
                    type="button"
                    aria-disabled={blocked}
                    aria-describedby={unsaved ? reasonId : undefined}
                    onClick={() => {
                        if (!blocked) router.post(url, {}, visit);
                    }}
                    className={`${button} ${
                        blocked
                            ? 'cursor-not-allowed bg-zinc-200 text-zinc-600'
                            : 'bg-green-700 text-white hover:bg-green-800'
                    }`}
                >
                    Publish
                </button>
            </div>
            <output id={reasonId} className="text-sm text-amber-800">
                {unsaved ? unsavedReason : ''}
            </output>
        </div>
    );
}
