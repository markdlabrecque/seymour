import { Link, router } from '@inertiajs/react';
import { useId, useState } from 'react';

import StatusBadge from '@/components/admin/StatusBadge';
import type { ContentType, Publication, PublicationStatus } from '@/components/fields/schema';
import Pagination, { type PageLink } from '@/components/Pagination';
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
    links: PageLink[];
    /** Whether entries of this type are drafts or published, and so can be filtered by it. */
    publishes: boolean;
    q: string | null;
    statusFilter: PublicationStatus | null;
}

export default function Index({ contentType, entries, links, publishes, q, statusFilter: status }: Props) {
    const { label, plural, adminPath } = contentType;
    const filtered = q !== null || status !== null;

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
            <Search
                // Clearing keeps this page mounted, so the key resets the fields to the address...
                key={`${adminPath}?${q ?? ''}&${status ?? ''}`}
                adminPath={adminPath}
                plural={plural}
                publishes={publishes}
                q={q}
                status={status}
                offersClear={filtered && (entries.length > 0 || links.length > 0)}
            />
            {entries.length === 0 ? (
                <p className="mt-6 text-zinc-600">
                    {links.length > 0 ? (
                        'There is nothing on this page.'
                    ) : filtered ? (
                        <>
                            {noMatch(plural.toLowerCase(), q, status)}{' '}
                            <Link href={adminPath} className="text-zinc-900 underline underline-offset-4">
                                Clear {q === null ? 'filter' : status === null ? 'search' : 'search and filter'}
                            </Link>
                        </>
                    ) : (
                        `No ${plural.toLowerCase()} yet. Start with a new one.`
                    )}
                </p>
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
            <Pagination links={links} />
        </AdminLayout>
    );
}

function noMatch(plural: string, q: string | null, status: PublicationStatus | null) {
    const kind = status === null ? plural : `${status} ${plural}`;

    return q === null ? `No ${kind}.` : `No ${kind} match “${q}”.`;
}

const control =
    'rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900';

interface SearchProps {
    adminPath: string;
    plural: string;
    publishes: boolean;
    q: string | null;
    status: PublicationStatus | null;
    /** Whether the form carries the link back to the whole list, which an empty result has itself. */
    offersClear: boolean;
}

/** Searches by visiting the list's address with the search and filter in it, from page one. */
function Search({ adminPath, plural, publishes, q, status, offersClear }: SearchProps) {
    const id = useId();
    const [text, setText] = useState(q ?? '');
    const [only, setOnly] = useState<string>(status ?? '');

    return (
        <search>
            <form
                className="mt-6 flex flex-wrap items-end gap-3"
                onSubmit={(event) => {
                    event.preventDefault();
                    router.get(adminPath, { q: text.trim() || undefined, status: only || undefined });
                }}
            >
                <div className="flex min-w-48 flex-1 flex-col gap-1">
                    <label htmlFor={`${id}q`} className="text-sm font-medium">
                        Search {plural.toLowerCase()} by title
                    </label>
                    <input
                        id={`${id}q`}
                        type="search"
                        maxLength={255}
                        value={text}
                        onChange={(event) => setText(event.target.value)}
                        className={control}
                    />
                </div>
                {publishes && (
                    <div className="flex flex-col gap-1">
                        <label htmlFor={`${id}status`} className="text-sm font-medium">
                            Status
                        </label>
                        <select
                            id={`${id}status`}
                            value={only}
                            onChange={(event) => setOnly(event.target.value)}
                            className={control}
                        >
                            <option value="">All</option>
                            <option value="draft">Draft</option>
                            <option value="published">Published</option>
                        </select>
                    </div>
                )}
                <button type="submit" className={`${control} font-medium hover:bg-zinc-100`}>
                    Search
                </button>
                {offersClear && (
                    <Link href={adminPath} className="py-2 text-sm underline underline-offset-4">
                        Clear
                    </Link>
                )}
            </form>
        </search>
    );
}
