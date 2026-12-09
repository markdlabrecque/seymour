import EntryForm, { useEntryForm } from '@/components/admin/EntryForm';
import PublicationControls from '@/components/admin/PublicationControls';
import StatusBadge, { type ArticleStatus } from '@/components/admin/StatusBadge';
import type { Entry, FieldSchema } from '@/components/fields/schema';
import AdminLayout from '@/layouts/AdminLayout';

interface Props {
    article: {
        id: number;
        slug: string;
        status: ArticleStatus;
    };
    schemaVersion: number;
    fields: FieldSchema[];
    entry: Entry;
}

export default function Edit({ article, schemaVersion, fields, entry }: Props) {
    const form = useEntryForm(fields, entry);

    return (
        <AdminLayout>
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="flex flex-wrap items-center gap-3">
                    <h1 className="text-2xl font-semibold tracking-tight">Edit article</h1>
                    <StatusBadge status={article.status} />
                </div>
                <PublicationControls
                    id={article.id}
                    slug={article.slug}
                    status={article.status}
                    unsaved={form.isDirty}
                    saving={form.processing}
                />
            </div>
            <div className="mt-6">
                <EntryForm
                    form={form}
                    schemaVersion={schemaVersion}
                    fields={fields}
                    action={{ method: 'put', url: `/admin/articles/${entry.id}` }}
                    submitLabel="Save changes"
                />
            </div>
        </AdminLayout>
    );
}
