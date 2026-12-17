import EntryForm, { useEntryForm } from '@/components/admin/EntryForm';
import PublicationControls from '@/components/admin/PublicationControls';
import StatusBadge from '@/components/admin/StatusBadge';
import { seenAfterPublication, seenIn } from '@/components/admin/version';
import type { ContentType, Entry, FieldSchema } from '@/components/fields/schema';
import AdminLayout from '@/layouts/AdminLayout';
import { useState } from 'react';

interface Props {
    contentType: ContentType;
    schemaVersion: number;
    fields: FieldSchema[];
    entry: Entry;
}

export default function Edit({ contentType, schemaVersion, fields, entry }: Props) {
    const form = useEntryForm(fields, entry);
    const url = `${contentType.adminPath}/${entry.id}`;
    // Not read from the props at each save: a refused save brings newer props with it, and those
    // must not quietly pass the next one.
    const [seen, setSeen] = useState(() => seenIn(entry));

    return (
        <AdminLayout>
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="flex flex-wrap items-center gap-3">
                    <h1 className="text-2xl font-semibold tracking-tight">Edit {contentType.label.toLowerCase()}</h1>
                    {entry.publication && <StatusBadge status={entry.publication.status} />}
                </div>
                {entry.publication && (
                    <PublicationControls
                        url={`${url}/publication`}
                        publicUrl={entry.publicUrl}
                        previewUrl={entry.previewUrl}
                        publication={entry.publication}
                        unsaved={form.isDirty}
                        saving={form.processing}
                        onDone={(done) => setSeen((before) => seenAfterPublication(before, done))}
                    />
                )}
            </div>
            <div className="mt-6">
                <EntryForm
                    form={form}
                    schemaVersion={schemaVersion}
                    fields={fields}
                    action={{ method: 'put', url }}
                    submitLabel="Save changes"
                    stored={{ seen, latest: entry.updatedAt, onSeen: setSeen }}
                />
            </div>
        </AdminLayout>
    );
}
