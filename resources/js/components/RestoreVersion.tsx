import { router } from '@inertiajs/react';
import { useState } from 'react';

const QUESTION = 'Restore this version? It is saved as a new version, so you can undo it from the history.';

/** Saves a version again, after asking. What refuses it is shown beside the button. */
export default function RestoreVersion({ url, updatedAt }: { url: string; updatedAt: string }) {
    const [refused, setRefused] = useState('');
    const [busy, setBusy] = useState(false);

    function restore() {
        if (!window.confirm(QUESTION)) return;
        setBusy(true);
        router.post(
            url,
            { updated_at: updatedAt },
            {
                onStart: () => setRefused(''),
                onError: (errors: Record<string, string>) =>
                    setRefused(errors['restore'] ?? errors['updated_at'] ?? Object.values(errors)[0] ?? ''),
                onFinish: () => setBusy(false),
            },
        );
    }

    return (
        <span className="flex min-w-0 flex-col gap-1">
            <button
                type="button"
                onClick={restore}
                disabled={busy}
                className="self-start font-medium underline underline-offset-4 disabled:opacity-60"
            >
                Restore
            </button>
            {refused && (
                <span role="alert" className="text-sm break-words text-red-700">
                    Not restored. {refused}
                </span>
            )}
        </span>
    );
}
