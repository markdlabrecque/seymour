import { Link } from '@inertiajs/react';

import ArticleList, { type ArticleSummary } from '@/components/ArticleList';
import Pagination, { type PageLink } from '@/components/Pagination';
import SiteLayout from '@/layouts/SiteLayout';

interface Props {
    articles: ArticleSummary[];
    links: PageLink[];
    /** The tag the list is filtered to, when it is. */
    tag: string | null;
}

export default function Index({ articles, links, tag }: Props) {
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
                    {links.length > 0
                        ? 'There is nothing on this page.'
                        : tag === null
                          ? 'Nothing has been published yet.'
                          : 'No published article has this tag.'}
                </p>
            ) : (
                <div className="mt-8">
                    <ArticleList articles={articles} />
                </div>
            )}
            <Pagination links={links} />
        </SiteLayout>
    );
}
