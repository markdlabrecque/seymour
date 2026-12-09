import SiteLayout from '@/layouts/SiteLayout';
import { formatDate } from '@/lib/date';

interface Props {
    article: {
        title: string;
        slug: string;
        publishedAt: string | null;
    };
    bodyHtml: string;
}

export default function Show({ article, bodyHtml }: Props) {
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
                </header>
                {/* The server renders this from the typed RichText tree and escapes every value. */}
                <div className="prose-body mt-8" dangerouslySetInnerHTML={{ __html: bodyHtml }} />
            </article>
        </SiteLayout>
    );
}
