import { Link } from '@inertiajs/react';

import StatusBadge, { type ArticleStatus } from '@/components/admin/StatusBadge';
import AdminLayout from '@/layouts/AdminLayout';
import { formatDate } from '@/lib/date';

interface Row {
    id: number;
    title: string;
    slug: string;
    status: ArticleStatus;
    updatedAt: string;
}

export default function Index({ articles }: { articles: Row[] }) {
    return (
        <AdminLayout>
            <div className="flex flex-wrap items-center justify-between gap-3">
                <h1 className="text-2xl font-semibold tracking-tight">Articles</h1>
                <Link
                    href="/admin/articles/create"
                    className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900"
                >
                    New article
                </Link>
            </div>
            {articles.length === 0 ? (
                <p className="mt-6 text-zinc-600">No articles yet. Start with a new one.</p>
            ) : (
                <ul className="mt-6 divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                    {articles.map((article) => (
                        <li key={article.id} className="flex flex-wrap items-center justify-between gap-2 px-4 py-3">
                            <div className="min-w-0">
                                <Link
                                    href={`/admin/articles/${article.id}/edit`}
                                    className="font-medium break-words hover:underline underline-offset-4"
                                >
                                    {article.title}
                                </Link>
                                <p className="text-sm text-zinc-500">
                                    /articles/{article.slug} · updated{' '}
                                    <time dateTime={article.updatedAt}>{formatDate(article.updatedAt)}</time>
                                </p>
                            </div>
                            <StatusBadge status={article.status} />
                        </li>
                    ))}
                </ul>
            )}
        </AdminLayout>
    );
}
