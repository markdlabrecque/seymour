export interface ImageText {
    image: { url: string; alt: string; width: number; height: number; srcset: string | null } | null;
    text: string | null;
}

// How wide an image draws beside its text, and alone in `SiteLayout`'s column.
const halfWidth = '(min-width: 42rem) 19rem, (min-width: 40rem) calc(50vw - 2.25rem), calc(100vw - 2rem)';
const fullWidth = '(min-width: 42rem) 39rem, (min-width: 40rem) calc(100vw - 3rem), calc(100vw - 2rem)';

/** An entry's rows of an image and plain text on its public page. Nothing when there are none. */
export default function ImageTextRows({ rows }: { rows: ImageText[] }) {
    if (rows.length === 0) return null;

    return (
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
                    {text && <p className="min-w-0 leading-7 break-words whitespace-pre-line text-zinc-800">{text}</p>}
                </div>
            ))}
        </div>
    );
}
