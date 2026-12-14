import { Link } from '@inertiajs/react';

import SiteLayout from '@/layouts/SiteLayout';
import { formatDate } from '@/lib/date';

interface Props {
    article: {
        title: string;
        slug: string;
        publishedAt: string | null;
    };
    bodyHtml: string;
    updatedOn: string | null;
    relatedArticle: { title: string; url: string } | null;
}

export default function Show({ article, bodyHtml, updatedOn, relatedArticle }: Props) {
    return (
        <SiteLayout>
            <article>
                <header>
                    <h1 className="text-3xl font-semibold tracking-tight sm:text-4xl">{article.title}</h1>
                    {article.publishedAt && (
                        <p className="mt-2 text-sm text-zinc-500">
                            <time dateTime={article.publishedAt}>{formatDate(article.publishedAt)}</time>
                        </p>
                    )}
                    {updatedOn && (
                        <p className="mt-1 text-sm text-zinc-500">
                            Updated <time dateTime={updatedOn}>{formatDate(updatedOn)}</time>
                        </p>
                    )}
                </header>
                {/* The server renders this from the typed RichText tree and escapes every value. */}
                <div className="prose-body mt-8" dangerouslySetInnerHTML={{ __html: bodyHtml }} />
                {relatedArticle && (
                    <aside aria-labelledby="related-article" className="mt-10 border-t border-zinc-200 pt-6">
                        <h2 id="related-article" className="text-sm font-medium text-zinc-500">
                            Related article
                        </h2>
                        <p className="mt-1">
                            <Link
                                href={relatedArticle.url}
                                className="text-lg font-medium underline underline-offset-4"
                            >
                                {relatedArticle.title}
                            </Link>
                        </p>
                    </aside>
                )}
            </article>
        </SiteLayout>
    );
}
