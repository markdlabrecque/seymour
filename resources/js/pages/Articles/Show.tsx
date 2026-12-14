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
}

export default function Show({ article, bodyHtml, updatedOn }: Props) {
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
            </article>
        </SiteLayout>
    );
}
