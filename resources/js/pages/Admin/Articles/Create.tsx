import EntryForm, { useEntryForm } from '@/components/admin/EntryForm';
import type { FieldSchema } from '@/components/fields/schema';
import AdminLayout from '@/layouts/AdminLayout';

interface Props {
    schemaVersion: number;
    fields: FieldSchema[];
}

export default function Create({ schemaVersion, fields }: Props) {
    const form = useEntryForm(fields);

    return (
        <AdminLayout>
            <h1 className="text-2xl font-semibold tracking-tight">New article</h1>
            <div className="mt-6">
                <EntryForm
                    form={form}
                    schemaVersion={schemaVersion}
                    fields={fields}
                    action={{ method: 'post', url: '/admin/articles' }}
                    submitLabel="Save draft"
                />
            </div>
        </AdminLayout>
    );
}
