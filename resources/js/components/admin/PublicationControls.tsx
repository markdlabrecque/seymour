import { Link, router, useForm } from '@inertiajs/react';
import { useId, useState, type FormEvent } from 'react';

import CopyPreviewLink from '@/components/admin/CopyPreviewLink';
import SaveFailure from '@/components/admin/SaveFailure';
import { useSaveFailure } from '@/components/admin/saveFailure';
import { keepsForm } from '@/components/admin/useUnsavedWarning';
import type { Entry, Publication } from '@/components/fields/schema';
import { formatLocalTime, useTimeZone } from '@/lib/date';

interface Props {
    /** Where publish and unpublish requests go, such as `/admin/articles/7/publication`. */
    url: string;
    publicUrl: string | null;
    /** Whether a live entry has held edits, which the preview then shows. */
    held: boolean;
    previewUrl: string | null;
    /** Where the shared preview link is asked for, such as `/admin/articles/7/preview-link`. */
    shareUrl: string;
    publication: Publication;
    unsaved: boolean;
    saving: boolean;
    /** Hears of the entry as it is stored after publishing or unpublishing it. */
    onDone: (entry: Entry) => void;
}

const button =
    'rounded-full px-4 py-2 text-sm font-medium transition duration-200 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent';

const secondary = `${button} border border-line bg-surface hover:bg-sunk disabled:opacity-60`;

// preserveState keeps the form mounted, so unsaved edits survive the visit...
const kept = { ...keepsForm, preserveScroll: true, preserveState: true };

export default function PublicationControls({
    url,
    publicUrl,
    previewUrl,
    shareUrl,
    held,
    publication,
    unsaved,
    saving,
    onDone,
}: Props) {
    const visit = {
        ...kept,
        onSuccess: (page: { props: Record<string, unknown> }) => onDone(page.props['entry'] as Entry),
    };
    const { status, publishedAt, canSchedule } = publication;
    const reasonId = useId();
    const panelId = useId();
    const [scheduling, setScheduling] = useState(false);
    const [refused, setRefused] = useState('');
    const timeZone = useTimeZone();
    const { failure, visitOptions } = useSaveFailure();

    // A plain link: a new tab keeps the form, and its unsaved changes, in this one.
    const preview = previewUrl && (
        <>
            <a
                href={previewUrl}
                target="_blank"
                rel="noreferrer"
                className="text-sm text-ink/80 underline underline-offset-4"
            >
                Preview<span className="sr-only"> (opens in a new tab)</span>
            </a>
            <CopyPreviewLink url={shareUrl} />
        </>
    );

    if (status === 'published') {
        const failed = visitOptions('Not unpublished', 'Unpublish');
        // Unpublishing saves held edits into the draft, so a field rule can refuse it. The form
        // hears nothing of a plain visit's errors, so they are shown here.
        const unpublish = {
            ...visit,
            ...failed,
            onStart: () => {
                setRefused('');
                failed.onStart();
            },
            onError: (errors: Record<string, string>) => setRefused(Object.values(errors)[0] ?? ''),
        };

        return (
            <div className="flex flex-wrap items-center gap-3">
                {publicUrl && (
                    <Link href={publicUrl} className="text-sm text-ink/80 underline underline-offset-4">
                        View public page
                    </Link>
                )}
                {held && preview}
                <button
                    type="button"
                    disabled={saving}
                    onClick={() => router.delete(url, unpublish)}
                    className={secondary}
                >
                    Unpublish
                </button>
                <SaveFailure failure={failure} />
                <output role="alert" className="text-sm text-danger">
                    {refused && (
                        <>
                            <strong className="font-semibold">Not unpublished.</strong> Your held edits no longer pass a
                            check: {refused} Fix them and press Publish changes or Save, or discard them, then try
                            again.
                        </>
                    )}
                </output>
            </div>
        );
    }

    if (status === 'scheduled') {
        return (
            <div className="flex flex-wrap items-center gap-3">
                {publishedAt && timeZone && (
                    <p className="text-sm text-ink/80">
                        Goes live <time dateTime={publishedAt}>{formatLocalTime(publishedAt)}</time> ({timeZone})
                    </p>
                )}
                {preview}
                <button
                    type="button"
                    disabled={saving}
                    onClick={() =>
                        router.delete(url, { ...visit, ...visitOptions('Schedule not cancelled', 'Cancel schedule') })
                    }
                    className={secondary}
                >
                    Cancel schedule
                </button>
                <SaveFailure failure={failure} />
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
        <div className="flex flex-col items-start gap-2 sm:items-end">
            <div className="flex flex-wrap items-center gap-3">
                {preview}
                {canSchedule && (
                    <button
                        type="button"
                        aria-expanded={scheduling}
                        aria-controls={scheduling ? panelId : undefined}
                        onClick={() => setScheduling(!scheduling)}
                        className={secondary}
                    >
                        Schedule
                    </button>
                )}
                <button
                    type="button"
                    aria-disabled={blocked}
                    aria-describedby={unsaved ? reasonId : undefined}
                    onClick={() => {
                        if (!blocked) router.post(url, {}, { ...visit, ...visitOptions('Not published', 'Publish') });
                    }}
                    className={`${button} ${
                        blocked ? 'cursor-not-allowed bg-sunk text-muted' : 'bg-ok text-ok-fg hover:brightness-110'
                    }`}
                >
                    Publish
                </button>
            </div>
            <output id={reasonId} className="text-sm text-warn">
                {unsaved ? unsavedReason : ''}
            </output>
            <SaveFailure failure={failure} />
            {canSchedule && scheduling && (
                <ScheduleForm
                    id={panelId}
                    url={url}
                    timeZone={timeZone}
                    blocked={blocked}
                    reasonId={reasonId}
                    options={{ ...visit, ...visitOptions('Not scheduled', 'Schedule publishing') }}
                />
            )}
        </div>
    );
}

interface ScheduleProps {
    id: string;
    url: string;
    timeZone: string | null;
    blocked: boolean;
    reasonId: string;
    options: typeof kept & { onSuccess: (page: { props: Record<string, unknown> }) => void } & ReturnType<
            ReturnType<typeof useSaveFailure>['visitOptions']
        >;
}

function ScheduleForm({ id, url, timeZone, blocked, reasonId, options }: ScheduleProps) {
    const inputId = useId();
    const zoneId = useId();
    const errorId = useId();
    // The input's value is a wall-clock time without an offset; `Date` reads it in the editor's zone.
    const [when, setWhen] = useState('');
    const form = useForm<{ publish_at: string }>({ publish_at: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        if (blocked || form.processing) return;

        // A request with no time publishes at once, so an empty field must never be sent.
        const chosen = new Date(when);
        if (Number.isNaN(chosen.getTime())) {
            form.setError('publish_at', 'Choose a date and time.');
            return;
        }

        form.transform(() => ({ publish_at: chosen.toISOString() }));
        form.post(url, options);
    }

    return (
        <form
            id={id}
            onSubmit={submit}
            noValidate
            className="flex flex-col items-start gap-2 rounded-lg border border-line bg-surface p-3"
        >
            <label htmlFor={inputId} className="text-sm font-medium">
                Go live on
            </label>
            <input
                id={inputId}
                type="datetime-local"
                value={when}
                onChange={(event) => {
                    setWhen(event.target.value);
                    form.clearErrors();
                }}
                aria-describedby={`${zoneId} ${errorId}`}
                aria-invalid={form.errors.publish_at !== undefined}
                className="rounded-md border border-line px-3 py-2 text-sm"
            />
            <p id={zoneId} className="text-sm text-muted">
                {timeZone && `Your time zone: ${timeZone}`}
            </p>
            <output id={errorId} className="text-sm text-danger">
                {form.errors.publish_at}
            </output>
            <button
                type="submit"
                aria-disabled={blocked || form.processing}
                aria-describedby={blocked ? reasonId : undefined}
                className={`${button} ${
                    blocked ? 'cursor-not-allowed bg-sunk text-muted' : 'bg-accent text-accent-fg hover:brightness-110'
                }`}
            >
                Schedule publishing
            </button>
        </form>
    );
}
