import { Link, router, usePage } from '@inertiajs/react';
import { useId, useState } from 'react';

import StatusBadge from '@/components/admin/StatusBadge';
import type { ContentType, Publication, PublicationStatus } from '@/components/fields/schema';
import Pagination, { type PageLink } from '@/components/Pagination';
import AdminLayout from '@/layouts/AdminLayout';
import { formatDate, formatLocalTime, useTimeZone } from '@/lib/date';

interface Row {
    id: number;
    title: string;
    publicUrl: string | null;
    publication: Publication | null;
    updatedAt: string;
    /** The words around a search's match outside the title, marked where they matched. */
    extract: { text: string; marked: boolean }[] | null;
}

interface Props {
    contentType: ContentType;
    /** Where the menu order is chosen, for a type that has one. */
    menuPath: string | null;
    entries: Row[];
    links: PageLink[];
    /** The statuses this type's entries can have, none for a type that doesn't publish. */
    statuses: PublicationStatus[];
    /** Whether the search reads the entries' text as well as their titles. */
    searchesText: boolean;
    q: string | null;
    statusFilter: PublicationStatus | null;
}

export default function Index({
    contentType,
    menuPath,
    entries,
    links,
    statuses,
    searchesText,
    q,
    statusFilter: status,
}: Props) {
    const { label, plural, adminPath } = contentType;
    const filtered = q !== null || status !== null;
    const { timeZone } = usePage().props;
    // The editor's own zone, as the Schedule control shows it; unknown while rendering on the server.
    const editorTimeZone = useTimeZone();

    return (
        <AdminLayout>
            <div className="flex flex-wrap items-center justify-between gap-3">
                <h1 className="text-2xl font-semibold tracking-tight">{plural}</h1>
                <div className="flex flex-wrap items-center gap-3">
                    {menuPath && (
                        <Link
                            href={menuPath}
                            className="rounded-md border border-zinc-300 bg-white px-4 py-2 text-sm font-medium hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900"
                        >
                            Menu order
                        </Link>
                    )}
                    <Link
                        href={`${adminPath}/create`}
                        className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900"
                    >
                        New {label.toLowerCase()}
                    </Link>
                </div>
            </div>
            <Search
                // Clearing keeps this page mounted, so the key resets the fields to what the address holds.
                key={`${adminPath}?${q ?? ''}&${status ?? ''}`}
                adminPath={adminPath}
                plural={plural}
                statuses={statuses}
                searchesText={searchesText}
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
                            <div className="min-w-0 flex-1 basis-80">
                                <Link
                                    href={`${adminPath}/${entry.id}/edit`}
                                    className="font-medium break-words hover:underline underline-offset-4"
                                >
                                    {entry.title}
                                </Link>
                                <p className="text-sm text-zinc-500">
                                    {entry.publicUrl && <>{entry.publicUrl} · </>}updated{' '}
                                    <time dateTime={entry.updatedAt}>{formatDate(entry.updatedAt, timeZone)}</time>
                                </p>
                                {entry.extract && (
                                    <p className="mt-1 text-sm break-words text-zinc-700">
                                        …
                                        {entry.extract.map((segment, index) =>
                                            segment.marked ? (
                                                // The segments of one extract never move.
                                                <mark key={index} className="bg-yellow-200 text-inherit">
                                                    {segment.text}
                                                </mark>
                                            ) : (
                                                segment.text
                                            ),
                                        )}
                                        …
                                    </p>
                                )}
                            </div>
                            {entry.publication && (
                                <div className="flex flex-wrap items-center gap-2">
                                    {entry.publication.status === 'scheduled' &&
                                        entry.publication.publishedAt &&
                                        editorTimeZone && (
                                            <p className="text-sm text-zinc-500">
                                                Goes live{' '}
                                                <time dateTime={entry.publication.publishedAt}>
                                                    {formatLocalTime(entry.publication.publishedAt)}
                                                </time>{' '}
                                                ({editorTimeZone})
                                            </p>
                                        )}
                                    <StatusBadge status={entry.publication.status} />
                                </div>
                            )}
                        </li>
                    ))}
                </ul>
            )}
            <Pagination links={links} />
        </AdminLayout>
    );
}

const statusLabels: Record<PublicationStatus, string> = {
    draft: 'Draft',
    scheduled: 'Scheduled',
    published: 'Published',
};

function noMatch(plural: string, q: string | null, status: PublicationStatus | null) {
    const kind = status === null ? plural : `${status} ${plural}`;

    return q === null ? `No ${kind}.` : `No ${kind} match “${q}”.`;
}

const control =
    'rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900';

interface SearchProps {
    adminPath: string;
    plural: string;
    statuses: PublicationStatus[];
    searchesText: boolean;
    q: string | null;
    status: PublicationStatus | null;
    /** Whether the form carries the link back to the whole list, which an empty result has itself. */
    offersClear: boolean;
}

/** Searches by visiting the list's address with the search and filter in it, from page one. */
function Search({ adminPath, plural, statuses, searchesText, q, status, offersClear }: SearchProps) {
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
                        Search {plural.toLowerCase()}
                        {searchesText ? '' : ' by title'}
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
                {statuses.length > 0 && (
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
                            {statuses.map((value) => (
                                <option key={value} value={value}>
                                    {statusLabels[value]}
                                </option>
                            ))}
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
