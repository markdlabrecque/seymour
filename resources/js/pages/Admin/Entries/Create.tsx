import EntryForm, { useEntryForm } from '@/components/admin/EntryForm';
import type { ContentType, FieldSchema } from '@/components/fields/schema';
import AdminLayout from '@/layouts/AdminLayout';

interface Props {
    contentType: ContentType;
    schemaVersion: number;
    fields: FieldSchema[];
}

export default function Create({ contentType, schemaVersion, fields }: Props) {
    const form = useEntryForm(fields);

    return (
        <AdminLayout>
            <h1 className="text-2xl font-semibold tracking-tight">New {contentType.label.toLowerCase()}</h1>
            <div className="mt-6">
                <EntryForm
                    form={form}
                    schemaVersion={schemaVersion}
                    fields={fields}
                    action={{ method: 'post', url: contentType.adminPath }}
                    submitLabel={contentType.createLabel}
                />
            </div>
        </AdminLayout>
    );
}
