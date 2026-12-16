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
    /** The tag the list is filtered to, when it is. */
    tag: string | null;
}

export default function Index({ articles, tag }: Props) {
    return (
        <SiteLayout>
            <h1 className="text-3xl font-semibold tracking-tight">
                {tag === null ? 'Articles' : `Articles tagged “${tag}”`}
            </h1>
            {tag !== null && (
                <p className="mt-2">
                    <Link href="/articles" className="text-sm underline underline-offset-4">
                        All articles
                    </Link>
                </p>
            )}
            {articles.length === 0 ? (
                <p className="mt-6 text-zinc-600">
                    {tag === null ? 'Nothing has been published yet.' : 'No published article has this tag.'}
                </p>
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
