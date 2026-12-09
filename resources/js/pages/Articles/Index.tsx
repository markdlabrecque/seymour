import { Link } from '@inertiajs/react';

import SiteLayout from '@/layouts/SiteLayout';
import { formatDate } from '@/lib/date';

interface Summary {
    title: string;
    slug: string;
    publishedAt: string | null;
}

interface Props {
    articles: Summary[];
}

export default function Index({ articles }: Props) {
    return (
        <SiteLayout>
            <h1 className="text-3xl font-semibold tracking-tight">Articles</h1>
            {articles.length === 0 ? (
                <p className="mt-6 text-zinc-600">Nothing has been published yet.</p>
            ) : (
                <ul className="mt-8 divide-y divide-zinc-200">
                    {articles.map((article) => (
                        <li key={article.slug} className="py-5">
                            <Link
                                href={`/articles/${article.slug}`}
                                className="text-lg font-medium hover:underline underline-offset-4"
                            >
                                {article.title}
                            </Link>
                            {article.publishedAt && (
                                <p className="mt-1 text-sm text-zinc-500">
                                    <time dateTime={article.publishedAt}>{formatDate(article.publishedAt)}</time>
                                </p>
                            )}
                        </li>
                    ))}
                </ul>
            )}
        </SiteLayout>
    );
}
