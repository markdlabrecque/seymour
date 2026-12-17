import { Link, usePage } from '@inertiajs/react';

import ImageTextRows, { type ImageText } from '@/components/ImageTextRows';
import SiteLayout from '@/layouts/SiteLayout';
import { formatDate } from '@/lib/date';

interface Props {
    article: {
        title: string;
        slug: string;
        publishedAt: string | null;
    };
    bodyHtml: string;
    tags: string[];
    updatedOn: string | null;
    relatedArticle: { title: string; url: string } | null;
    image: { url: string; alt: string; width: number; height: number; srcset: string | null } | null;
    image_texts: ImageText[];
}

// How wide `SiteLayout`'s column draws an image, so the browser can pick from the `srcset`.
const imageSizes = '(min-width: 42rem) 39rem, (min-width: 40rem) calc(100vw - 3rem), calc(100vw - 2rem)';

export default function Show({ article, bodyHtml, tags, updatedOn, relatedArticle, image, image_texts: rows }: Props) {
    const { timeZone } = usePage().props;

    return (
        <SiteLayout>
            <article>
                <header>
                    <h1 className="text-3xl font-semibold tracking-tight sm:text-4xl">{article.title}</h1>
                    {article.publishedAt && (
                        <p className="mt-2 text-sm text-zinc-500">
                            <time dateTime={article.publishedAt}>{formatDate(article.publishedAt, timeZone)}</time>
                        </p>
                    )}
                    {updatedOn && (
                        <p className="mt-1 text-sm text-zinc-500">
                            Updated <time dateTime={updatedOn}>{formatDate(updatedOn, timeZone)}</time>
                        </p>
                    )}
                    {tags.length > 0 && (
                        <ul aria-label="Tags" className="mt-3 flex flex-wrap gap-2">
                            {tags.map((tag) => (
                                <li key={tag}>
                                    <Link
                                        href={`/articles?${new URLSearchParams({ tag })}`}
                                        className="rounded-full bg-zinc-100 px-3 py-1 text-sm hover:bg-zinc-200"
                                    >
                                        {tag}
                                    </Link>
                                </li>
                            ))}
                        </ul>
                    )}
                </header>
                {image && (
                    <img
                        src={image.url}
                        srcSet={image.srcset ?? undefined}
                        sizes={image.srcset ? imageSizes : undefined}
                        alt={image.alt}
                        width={image.width}
                        height={image.height}
                        className="mt-8 h-auto max-w-full rounded-lg"
                    />
                )}
                {/* The server renders this from the typed RichText tree and escapes every value. */}
                <div className="prose-body mt-8" dangerouslySetInnerHTML={{ __html: bodyHtml }} />
                <ImageTextRows rows={rows} />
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
