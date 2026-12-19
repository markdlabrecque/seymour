import { formatLocalTime } from '@/lib/date';

const button =
    'rounded-full px-3 py-1.5 text-sm font-medium transition duration-200 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent disabled:opacity-60';

interface Props {
    savedAt: string;
    /** Set once another copy was dealt with, so that this one doesn't read as the same one still there. */
    older: boolean;
    disabled: boolean;
    onRestore: () => void;
    onDiscard: () => void;
}

export default function DraftOffer({ savedAt, older, disabled, onRestore, onDiscard }: Props) {
    return (
        <section
            aria-label="Unsaved writing"
            className="flex flex-wrap items-center justify-between gap-3 rounded-md border border-warn/30 bg-warn-soft px-4 py-3 text-sm text-warn"
        >
            <p>
                {older ? 'You also have older unsaved writing' : 'You have unsaved writing'} from{' '}
                <time dateTime={savedAt}>{formatLocalTime(savedAt)}</time>.
            </p>
            <div className="flex gap-2">
                <button
                    type="button"
                    disabled={disabled}
                    onClick={onRestore}
                    className={`${button} bg-accent text-accent-fg hover:brightness-110`}
                >
                    Restore
                </button>
                <button type="button" onClick={onDiscard} className={`${button} border border-line bg-surface`}>
                    Discard
                </button>
            </div>
        </section>
    );
}
