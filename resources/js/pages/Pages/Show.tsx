import ImageTextRows, { type ImageText } from '@/components/ImageTextRows';
import SiteLayout from '@/layouts/SiteLayout';

interface Props {
    title: string;
    body: string;
    image_texts: ImageText[];
}

export default function Show({ title, body, image_texts: rows }: Props) {
    return (
        <SiteLayout>
            <article>
                <h1 className="text-3xl font-semibold tracking-tight sm:text-4xl">{title}</h1>
                {/* The server renders this from the typed RichText tree and escapes every value. */}
                <div className="prose-body mt-8" dangerouslySetInnerHTML={{ __html: body }} />
                <ImageTextRows rows={rows} />
            </article>
        </SiteLayout>
    );
}
