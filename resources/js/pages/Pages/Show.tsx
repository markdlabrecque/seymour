import SiteLayout from '@/layouts/SiteLayout';

interface Image {
    url: string;
    alt: string;
    width: number;
    height: number;
    srcset: string | null;
}

interface Props {
    title: string;
    body: string;
    image_texts: { image: Image | null; text: string | null }[];
}

// How wide an image draws beside its text, and alone in `SiteLayout`'s column.
const halfWidth = '(min-width: 42rem) 19rem, (min-width: 40rem) calc(50vw - 2.25rem), calc(100vw - 2rem)';
const fullWidth = '(min-width: 42rem) 39rem, (min-width: 40rem) calc(100vw - 3rem), calc(100vw - 2rem)';

export default function Show({ title, body, image_texts: rows }: Props) {
    return (
        <SiteLayout>
            <article>
                <h1 className="text-3xl font-semibold tracking-tight sm:text-4xl">{title}</h1>
                {/* The server renders this from the typed RichText tree and escapes every value. */}
                <div className="prose-body mt-8" dangerouslySetInnerHTML={{ __html: body }} />
                {rows.length > 0 && (
                    <div className="mt-10 space-y-8">
                        {rows.map(({ image, text }, index) => (
                            <div
                                key={index}
                                className={image && text ? 'grid items-start gap-4 sm:grid-cols-2 sm:gap-6' : undefined}
                            >
                                {image && (
                                    <img
                                        src={image.url}
                                        srcSet={image.srcset ?? undefined}
                                        sizes={image.srcset ? (text ? halfWidth : fullWidth) : undefined}
                                        alt={image.alt}
                                        width={image.width}
                                        height={image.height}
                                        className="h-auto max-w-full rounded-lg"
                                    />
                                )}
                                {text && (
                                    <p className="min-w-0 leading-7 break-words whitespace-pre-line text-zinc-800">
                                        {text}
                                    </p>
                                )}
                            </div>
                        ))}
                    </div>
                )}
            </article>
        </SiteLayout>
    );
}
