import { Link } from '@inertiajs/react';

import StatusBadge from '@/components/admin/StatusBadge';
import type { ContentType, Publication } from '@/components/fields/schema';
import AdminLayout from '@/layouts/AdminLayout';
import { formatDate } from '@/lib/date';

interface Row {
    id: number;
    title: string;
    publicUrl: string | null;
    publication: Publication | null;
    updatedAt: string;
}

interface Props {
    contentType: ContentType;
    entries: Row[];
}

export default function Index({ contentType, entries }: Props) {
    const { label, plural, adminPath } = contentType;

    return (
        <AdminLayout>
            <div className="flex flex-wrap items-center justify-between gap-3">
                <h1 className="text-2xl font-semibold tracking-tight">{plural}</h1>
                <Link
                    href={`${adminPath}/create`}
                    className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900"
                >
                    New {label.toLowerCase()}
                </Link>
            </div>
            {entries.length === 0 ? (
                <p className="mt-6 text-zinc-600">No {plural.toLowerCase()} yet. Start with a new one.</p>
            ) : (
                <ul className="mt-6 divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                    {entries.map((entry) => (
                        <li key={entry.id} className="flex flex-wrap items-center justify-between gap-2 px-4 py-3">
                            <div className="min-w-0">
                                <Link
                                    href={`${adminPath}/${entry.id}/edit`}
                                    className="font-medium break-words hover:underline underline-offset-4"
                                >
                                    {entry.title}
                                </Link>
                                <p className="text-sm text-zinc-500">
                                    {entry.publicUrl && <>{entry.publicUrl} · </>}updated{' '}
                                    <time dateTime={entry.updatedAt}>{formatDate(entry.updatedAt)}</time>
                                </p>
                            </div>
                            {entry.publication && <StatusBadge status={entry.publication.status} />}
                        </li>
                    ))}
                </ul>
            )}
        </AdminLayout>
    );
}
