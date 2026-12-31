import { useEffect, useRef } from 'react';

interface Props {
    message: string;
    /** The stored entry's edit page. */
    currentUrl: string;
    saving: boolean;
    onSaveAnyway: () => void;
    /** What was refused, such as `Not published`. */
    label?: string;
    /** The retry button, which names the action that was refused. */
    anywayLabel?: string;
}

export default function SaveConflict({
    message,
    currentUrl,
    saving,
    onSaveAnyway,
    label = 'Not saved',
    anywayLabel = 'Save mine anyway',
}: Props) {
    const box = useRef<HTMLDivElement>(null);

    // The notice arrives above the button just pressed, which can leave its choices off screen.
    useEffect(() => {
        box.current?.scrollIntoView({ block: 'nearest' });
    }, []);

    return (
        <div
            ref={box}
            role="alert"
            className="flex scroll-mb-6 flex-wrap items-center justify-between gap-3 rounded-md border border-warn/30 bg-warn-soft px-4 py-3 text-sm text-warn"
        >
            <p>
                <strong className="font-semibold">{label}.</strong> {message} What you typed is still here.
            </p>
            <div className="flex flex-wrap items-center gap-3">
                {/* A new tab keeps this one, and everything typed in it. */}
                <a href={currentUrl} target="_blank" rel="noreferrer" className="underline underline-offset-4">
                    Open the current copy<span className="sr-only"> (opens in a new tab)</span>
                </a>
                <button
                    type="button"
                    disabled={saving}
                    onClick={onSaveAnyway}
                    className="rounded-full bg-accent px-3 py-1.5 font-medium text-accent-fg hover:brightness-110 transition duration-200 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent disabled:opacity-60"
                >
                    {anywayLabel}
                </button>
            </div>
        </div>
    );
}
