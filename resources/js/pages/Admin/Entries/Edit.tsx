import { Link } from '@inertiajs/react';
import EntryForm, { useEntryForm } from '@/components/admin/EntryForm';
import PublicationControls from '@/components/admin/PublicationControls';
import StatusBadge from '@/components/admin/StatusBadge';
import { heldNotice, seenAfterPublication, seenIn } from '@/components/admin/version';
import type { ContentType, Entry, FieldSchema } from '@/components/fields/schema';
import AdminLayout from '@/layouts/AdminLayout';
import { useState } from 'react';

interface Props {
    contentType: ContentType;
    schemaVersion: number;
    fields: FieldSchema[];
    entry: Entry;
    /** Whether the form holds edits to a live entry that visitors don't see yet. */
    held: boolean;
    /** What the held edits named that has been deleted since. */
    leftOut: string[];
    /** The entry's earlier versions; null for a type that keeps none. */
    historyUrl: string | null;
}

export default function Edit({ contentType, schemaVersion, fields, entry, held, leftOut, historyUrl }: Props) {
    const form = useEntryForm(fields, entry);
    const url = `${contentType.adminPath}/${entry.id}`;
    // Not read from the props at each save: a refused save brings newer props with it, and those
    // must not quietly pass the next one.
    const [seen, setSeen] = useState(() => seenIn(entry));
    const [shown, setShown] = useState({ held, leftOut });
    const notice = heldNotice(shown, seen, entry.updatedAt, { held, leftOut });
    // The props are new objects at each visit, so compare what they say, or this never settles.
    if (notice.held !== shown.held || notice.leftOut.join() !== shown.leftOut.join()) setShown(notice);

    return (
        <AdminLayout>
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="flex flex-wrap items-center gap-3">
                    <h1 className="text-2xl font-semibold tracking-tight">Edit {contentType.label.toLowerCase()}</h1>
                    {entry.publication && <StatusBadge status={entry.publication.status} />}
                    {historyUrl && (
                        <Link href={historyUrl} className="text-sm text-ink/80 underline underline-offset-4">
                            History
                        </Link>
                    )}
                </div>
                {entry.publication && (
                    <PublicationControls
                        url={`${url}/publication`}
                        publicUrl={entry.publicUrl}
                        previewUrl={entry.previewUrl}
                        shareUrl={`${url}/preview-link`}
                        held={notice.held}
                        publication={entry.publication}
                        unsaved={form.isDirty}
                        saving={form.processing}
                        onDone={(done) => setSeen((before) => seenAfterPublication(before, done))}
                    />
                )}
            </div>
            {notice.held && entry.publication?.status === 'published' && (
                <p className="mt-4 rounded-2xl border border-info/30 bg-info-soft px-4 py-3 text-sm text-info">
                    This form shows edits that are not live yet. Visitors see the published version until you press
                    Publish changes.
                    {notice.leftOut.length > 0 && ` Left out, as it was deleted: ${notice.leftOut.join(', ')}.`}{' '}
                    <Link href={`${url}/held-edit`} className="font-medium underline underline-offset-4">
                        Compare with live
                    </Link>
                </p>
            )}
            <div className="mt-6">
                <EntryForm
                    form={form}
                    schemaVersion={schemaVersion}
                    fields={fields}
                    action={{ method: 'put', url }}
                    submitLabel="Save changes"
                    stored={{ seen, latest: entry.updatedAt, onSeen: setSeen }}
                    live={entry.publication?.status === 'published'}
                />
            </div>
        </AdminLayout>
    );
}
