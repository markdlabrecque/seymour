import ArticleForm from '@/components/admin/ArticleForm';
import AdminLayout from '@/layouts/AdminLayout';

export default function Create() {
    return (
        <AdminLayout>
            <h1 className="text-2xl font-semibold tracking-tight">New article</h1>
            <div className="mt-6">
                <ArticleForm
                    initial={{ title: '', slug: '', body: { type: 'doc', content: [{ type: 'paragraph' }] } }}
                    action={{ method: 'post', url: '/admin/articles' }}
                    submitLabel="Save draft"
                />
            </div>
        </AdminLayout>
    );
}
