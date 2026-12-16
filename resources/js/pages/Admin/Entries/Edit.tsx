import EntryForm, { useEntryForm } from '@/components/admin/EntryForm';
import PublicationControls from '@/components/admin/PublicationControls';
import StatusBadge from '@/components/admin/StatusBadge';
import type { ContentType, Entry, FieldSchema } from '@/components/fields/schema';
import AdminLayout from '@/layouts/AdminLayout';

interface Props {
    contentType: ContentType;
    schemaVersion: number;
    fields: FieldSchema[];
    entry: Entry;
}

export default function Edit({ contentType, schemaVersion, fields, entry }: Props) {
    const form = useEntryForm(fields, entry);
    const url = `${contentType.adminPath}/${entry.id}`;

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
                        status={entry.publication.status}
                        unsaved={form.isDirty}
                        saving={form.processing}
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
                />
            </div>
        </AdminLayout>
    );
}
