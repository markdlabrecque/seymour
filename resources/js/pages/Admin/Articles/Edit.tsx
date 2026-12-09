import { useForm } from '@inertiajs/react';
import type { JSONContent } from '@tiptap/core';

import ArticleForm, { type ArticleFields } from '@/components/admin/ArticleForm';
import PublicationControls from '@/components/admin/PublicationControls';
import StatusBadge, { type ArticleStatus } from '@/components/admin/StatusBadge';
import AdminLayout from '@/layouts/AdminLayout';

interface Props {
    article: {
        id: number;
        title: string;
        slug: string;
        body: JSONContent;
        status: ArticleStatus;
        published_at: string | null;
    };
}

export default function Edit({ article }: Props) {
    const form = useForm<ArticleFields>({ title: article.title, slug: article.slug, body: article.body });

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
                <ArticleForm
                    form={form}
                    action={{ method: 'put', url: `/admin/articles/${article.id}` }}
                    submitLabel="Save changes"
                    slugLocked={article.published_at !== null}
                />
            </div>
        </AdminLayout>
    );
}
