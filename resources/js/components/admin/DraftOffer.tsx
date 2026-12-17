import { formatLocalTime } from '@/lib/date';

const button =
    'rounded-md px-3 py-1.5 text-sm font-medium focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900 disabled:opacity-60';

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
            className="flex flex-wrap items-center justify-between gap-3 rounded-md border border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-900"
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
                    className={`${button} bg-zinc-900 text-white hover:bg-zinc-700`}
                >
                    Restore
                </button>
                <button type="button" onClick={onDiscard} className={`${button} border border-zinc-300 bg-white`}>
                    Discard
                </button>
            </div>
        </section>
    );
}
