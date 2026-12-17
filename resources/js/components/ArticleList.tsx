import { Link, usePage } from '@inertiajs/react';

import { formatDate } from '@/lib/date';

export interface ArticleSummary {
    title: string;
    slug: string;
    publishedAt: string | null;
    summary: string | null;
    image: { url: string; srcset: string | null } | null;
}

export default function ArticleList({ articles }: { articles: ArticleSummary[] }) {
    const { timeZone } = usePage().props;

    return (
        <ul className="divide-y divide-zinc-200">
            {articles.map((article) => (
                <li key={article.slug} className="flex items-start gap-4 py-5">
                    <div className="min-w-0 flex-1">
                        <Link
                            href={`/articles/${article.slug}`}
                            className="text-lg font-medium hover:underline underline-offset-4"
                        >
                            {article.title}
                        </Link>
                        {article.publishedAt && (
                            <p className="mt-1 text-sm text-zinc-500">
                                <time dateTime={article.publishedAt}>{formatDate(article.publishedAt, timeZone)}</time>
                            </p>
                        )}
                        {article.summary && <p className="mt-2 text-zinc-600">{article.summary}</p>}
                    </div>
                    {article.image && (
                        // Empty alt: the title beside it already names the article.
                        <img
                            src={article.image.url}
                            srcSet={article.image.srcset ?? undefined}
                            sizes={article.image.srcset ? '6rem' : undefined}
                            alt=""
                            className="size-24 shrink-0 rounded-lg object-cover"
                        />
                    )}
                </li>
            ))}
        </ul>
    );
}
