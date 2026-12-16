import { Link } from '@inertiajs/react';

import ArticleList, { type ArticleSummary } from '@/components/ArticleList';
import PageContent, { type PageProps } from '@/components/PageContent';
import SiteLayout from '@/layouts/SiteLayout';

interface Props {
    /** The page chosen for the front page, while it is published. */
    page: PageProps | null;
    articles: ArticleSummary[];
}

export default function Home({ page, articles }: Props) {
    // The chosen page's title is the h1 when there is one.
    const Heading = page === null ? 'h1' : 'h2';

    return (
        <SiteLayout>
            {page !== null && <PageContent {...page} />}
            <section aria-labelledby="newest-articles" className={page === null ? undefined : 'mt-12'}>
                <Heading
                    id="newest-articles"
                    className={`font-semibold tracking-tight ${page === null ? 'text-3xl' : 'text-xl'}`}
                >
                    Newest articles
                </Heading>
                {articles.length === 0 ? (
                    <p className="mt-6 text-zinc-600">Nothing has been published yet.</p>
                ) : (
                    <div className="mt-3">
                        <ArticleList articles={articles} />
                    </div>
                )}
                <p className="mt-6">
                    <Link href="/articles" className="text-sm underline underline-offset-4">
                        All articles
                    </Link>
                </p>
            </section>
        </SiteLayout>
    );
}
