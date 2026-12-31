import { Link } from '@inertiajs/react';

import type { ContentType } from '@/components/fields/schema';
import AdminLayout from '@/layouts/AdminLayout';

interface Image {
    url: string;
    alt: string;
    srcset: string | null;
}

interface Related {
    title: string;
    published: boolean;
}

interface ShownTag {
    name: string;
    published: boolean;
}

interface Row {
    image: Image | null;
    text: string | null;
}

/** A field's value as the server shows it, by the field's kind; null is empty. */
type Value = string | boolean | Image | Related | ShownTag[] | Row[] | null;

interface Change {
    name: string;
    label: string;
    kind: string;
    live: Value;
    held: Value;
}

interface Props {
    contentType: ContentType;
    entry: { id: number; title: string };
    editUrl: string;
    /** Only the fields publishing would change, in form order. */
    changes: Change[];
    /** What the held edits named that has been deleted since. */
    leftOut: string[];
}

export default function Changes({ contentType, entry, editUrl, changes, leftOut }: Props) {
    return (
        <AdminLayout>
            <h1 className="text-2xl font-semibold tracking-tight">What publishing changes</h1>
            <p className="mt-1 text-muted">
                {contentType.label}: {entry.title}
            </p>
            <p className="mt-4 text-sm text-muted">
                This compares the saved held edits with what visitors see now. Unsaved typing in an open editor is not
                included.
            </p>
            <p className="mt-2">
                <Link href={editUrl} className="text-ink underline underline-offset-4">
                    Back to the editor
                </Link>
            </p>
            {leftOut.length > 0 && (
                <p className="mt-4 rounded-2xl border border-info/30 bg-info-soft px-4 py-3 text-sm text-info">
                    Left out, as it was deleted: {leftOut.join(', ')}.
                </p>
            )}
            {changes.length === 0 ? (
                <p className="mt-6">Publishing changes nothing.</p>
            ) : (
                changes.map((change) => (
                    <section key={change.name} className="mt-6 rounded-2xl border border-line bg-surface px-4 py-3">
                        <h2 className="font-semibold">{change.label}</h2>
                        <div className="mt-3 grid gap-4 md:grid-cols-2">
                            <div>
                                <h3 className="text-sm text-muted">Live now</h3>
                                <Shown kind={change.kind} value={change.live} />
                            </div>
                            <div>
                                <h3 className="text-sm text-muted">After publishing</h3>
                                <Shown kind={change.kind} value={change.held} />
                            </div>
                        </div>
                    </section>
                ))
            )}
        </AdminLayout>
    );
}

function Shown({ kind, value }: { kind: string; value: Value }) {
    if (value === null) return <p className="mt-1 text-muted">None</p>;
    if (typeof value === 'boolean') return <p className="mt-1">{value ? 'Yes' : 'No'}</p>;
    if (typeof value === 'string') {
        // The server makes this HTML from the document, escaping every value in it.
        if (kind === 'richText') return <div className="prose-body mt-1" dangerouslySetInnerHTML={{ __html: value }} />;
        return <p className="mt-1 whitespace-pre-wrap">{value}</p>;
    }
    if (kind === 'tags' && Array.isArray(value)) {
        return (
            <ol className="mt-1 list-decimal pl-5">
                {(value as ShownTag[]).map((tag) => (
                    <li key={tag.name}>
                        {tag.name}
                        {!tag.published && <span className="text-muted"> (not shown to visitors)</span>}
                    </li>
                ))}
            </ol>
        );
    }
    if (Array.isArray(value)) {
        return (
            <ol className="mt-1 list-decimal space-y-2 pl-5">
                {(value as Row[]).map((row, index) => (
                    <li key={index}>
                        {row.image ? <Thumbnail image={row.image} /> : <p className="text-muted">No image</p>}
                        {row.text !== null && <p className="whitespace-pre-wrap">{row.text}</p>}
                    </li>
                ))}
            </ol>
        );
    }
    if ('url' in value) return <Thumbnail image={value} />;
    return (
        <p className="mt-1">
            {value.title}
            {!value.published && <span className="text-muted"> (not published)</span>}
        </p>
    );
}

function Thumbnail({ image }: { image: Image }) {
    return (
        <figure className="mt-1">
            <img
                src={image.url}
                srcSet={image.srcset ?? undefined}
                sizes="8rem"
                alt={image.alt}
                className="h-24 w-32 rounded-lg object-cover"
            />
            <figcaption className="text-sm text-muted">
                {image.alt === '' ? 'No alt text' : `Alt: ${image.alt}`}
            </figcaption>
        </figure>
    );
}
