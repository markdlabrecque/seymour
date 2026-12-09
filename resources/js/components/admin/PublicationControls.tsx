import { Link } from '@inertiajs/react';

import type { ArticleStatus } from '@/components/admin/StatusBadge';

interface Props {
    id: number;
    slug: string;
    status: ArticleStatus;
}

const button =
    'rounded-md px-4 py-2 text-sm font-medium focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900';

export default function PublicationControls({ id, slug, status }: Props) {
    const url = `/admin/articles/${id}/publication`;

    if (status === 'published') {
        return (
            <div className="flex flex-wrap items-center gap-3">
                <Link href={`/articles/${slug}`} className="text-sm text-zinc-700 underline underline-offset-4">
                    View public page
                </Link>
                <Link
                    href={url}
                    method="delete"
                    as="button"
                    preserveScroll
                    className={`${button} border border-zinc-300 bg-white hover:bg-zinc-100`}
                >
                    Unpublish
                </Link>
            </div>
        );
    }

    return (
        <Link
            href={url}
            method="post"
            as="button"
            preserveScroll
            className={`${button} bg-green-700 text-white hover:bg-green-800`}
        >
            Publish
        </Link>
    );
}
