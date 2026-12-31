import ImageTextRows, { type ImageText } from '@/components/ImageTextRows';

export interface PageProps {
    title: string;
    body: string;
    image_texts: ImageText[];
}

export default function PageContent({ title, body, image_texts: rows }: PageProps) {
    return (
        <article>
            <h1 className="text-3xl font-semibold tracking-tight sm:text-4xl">{title}</h1>
            {/* The server renders this from the typed RichText tree and escapes every value. */}
            <div className="prose-body mt-8" dangerouslySetInnerHTML={{ __html: body }} />
            <ImageTextRows rows={rows} />
        </article>
    );
}
