import { useHttp } from '@inertiajs/react';
import { useState } from 'react';

const NOTE = 'It shows the latest saved version, not a copy of it, until you publish.';

/** Copies a link at which anyone can read the saved draft or held edits without signing in. */
export default function CopyPreviewLink({ url }: { url: string }) {
    const http = useHttp<Record<string, never>, { url: string }>({});
    const [copied, setCopied] = useState(false);
    // Shown when the clipboard is missing or refuses, so the address can be copied by hand.
    const [shown, setShown] = useState<string | null>(null);
    const [failed, setFailed] = useState('');

    async function copy(link: string) {
        try {
            await navigator.clipboard.writeText(link);
            setCopied(true);
        } catch {
            setShown(link);
        }
    }

    function request() {
        if (http.processing) return;
        setCopied(false);
        setShown(null);
        setFailed('');
        http.post(url, {
            onSuccess: (response) => void copy(response.url),
            onError: (errors) => setFailed(Object.values(errors)[0] ?? 'The link could not be made.'),
            onHttpException: () => setFailed('The link could not be made. Try again.'),
            onNetworkError: () => setFailed('The link could not be made. Check your connection and try again.'),
            // The callbacks above already show what went wrong.
        }).catch(() => {});
    }

    return (
        <span className="flex flex-col items-start gap-1">
            <button
                type="button"
                onClick={request}
                aria-disabled={http.processing}
                className="text-sm text-ink/80 underline underline-offset-4"
            >
                Copy preview link
            </button>
            <output className="text-sm text-muted">{copied && `Link copied. ${NOTE}`}</output>
            {shown && (
                <label className="flex flex-col gap-1 text-sm text-muted">
                    Copy this link. {NOTE}
                    <input
                        readOnly
                        value={shown}
                        ref={(input) => input?.select()}
                        onFocus={(event) => event.currentTarget.select()}
                        className="w-72 rounded-md border border-line px-2 py-1 text-ink"
                    />
                </label>
            )}
            <output role="alert" className="text-sm text-danger">
                {failed}
            </output>
        </span>
    );
}
