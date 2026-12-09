import { useForm } from '@inertiajs/react';

import ArticleForm, { type ArticleFields } from '@/components/admin/ArticleForm';
import AdminLayout from '@/layouts/AdminLayout';

export default function Create() {
    const form = useForm<ArticleFields>({
        title: '',
        slug: '',
        body: { type: 'doc', content: [{ type: 'paragraph' }] },
    });

    return (
        <AdminLayout>
            <h1 className="text-2xl font-semibold tracking-tight">New article</h1>
            <div className="mt-6">
                <ArticleForm form={form} action={{ method: 'post', url: '/admin/articles' }} submitLabel="Save draft" />
            </div>
        </AdminLayout>
    );
}
