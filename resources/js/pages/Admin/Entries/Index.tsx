import { Link, router, usePage } from '@inertiajs/react';
import { useId, useState } from 'react';

import StatusBadge from '@/components/admin/StatusBadge';
import Extract, { type Segment } from '@/components/Extract';
import type { ContentType, Publication, PublicationStatus } from '@/components/fields/schema';
import Pagination, { type PageLink } from '@/components/Pagination';
import AdminLayout from '@/layouts/AdminLayout';
import { formatDate, formatLocalTime, useTimeZone } from '@/lib/date';

interface Row {
    id: number;
    title: string;
    publicUrl: string | null;
    publication: Publication | null;
    /** Whether a live entry has edits waiting to be published. */
    held: boolean;
    updatedAt: string;
    /** The words around a search's match outside the title, marked where they matched. */
    extract: Segment[] | null;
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
                            className="rounded-full border border-line bg-surface px-4 py-2 text-sm font-medium hover:bg-sunk transition duration-200 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
                        >
                            Menu order
                        </Link>
                    )}
                    <Link
                        href={`${adminPath}/create`}
                        className="rounded-full bg-accent px-4 py-2 text-sm font-medium text-accent-fg hover:brightness-110 transition duration-200 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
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
                <p className="mt-6 text-muted">
                    {links.length > 0 ? (
                        'There is nothing on this page.'
                    ) : filtered ? (
                        <>
                            {noMatch(plural.toLowerCase(), q, status)}{' '}
                            <Link href={adminPath} className="text-ink underline underline-offset-4">
                                Clear {q === null ? 'filter' : status === null ? 'search' : 'search and filter'}
                            </Link>
                        </>
                    ) : (
                        `No ${plural.toLowerCase()} yet. Start with a new one.`
                    )}
                </p>
            ) : (
                <ul className="mt-6 grid gap-2.5">
                    {entries.map((entry, index) => (
                        <li
                            key={entry.id}
                            // Rows rise in one after another; later ones on a long page come in together.
                            style={{ animationDelay: `${Math.min(index, 10) * 45}ms` }}
                            className="flex animate-rise flex-wrap items-center justify-between gap-2 rounded-2xl border border-line bg-surface px-4 py-3 backdrop-blur transition duration-300 ease-spring hover:-translate-y-0.5 hover:shadow-[0_12px_30px_-16px_rgb(10_60_50/0.45)]"
                        >
                            <div className="min-w-0 flex-1 basis-80">
                                <Link
                                    href={`${adminPath}/${entry.id}/edit`}
                                    className="font-medium break-words hover:underline underline-offset-4"
                                >
                                    {entry.title}
                                </Link>
                                <p className="text-sm text-muted">
                                    {entry.publicUrl && <>{entry.publicUrl} · </>}updated{' '}
                                    <time dateTime={entry.updatedAt}>{formatDate(entry.updatedAt, timeZone)}</time>
                                </p>
                                {entry.extract && (
                                    <p className="mt-1 text-sm break-words text-ink/80">
                                        …
                                        <Extract segments={entry.extract} />…
                                    </p>
                                )}
                            </div>
                            {entry.publication && (
                                <div className="flex flex-wrap items-center gap-2">
                                    {entry.publication.status === 'scheduled' &&
                                        entry.publication.publishedAt &&
                                        editorTimeZone && (
                                            <p className="text-sm text-muted">
                                                Goes live{' '}
                                                <time dateTime={entry.publication.publishedAt}>
                                                    {formatLocalTime(entry.publication.publishedAt)}
                                                </time>{' '}
                                                ({editorTimeZone})
                                            </p>
                                        )}
                                    <StatusBadge status={entry.publication.status} />
                                    {entry.held && (
                                        <span className="inline-flex animate-pop items-center gap-1.5 rounded-full bg-warn-soft px-2.5 py-0.5 text-xs font-medium text-warn">
                                            Edits not published
                                        </span>
                                    )}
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
    'rounded-full border border-line bg-surface px-3 py-2 text-sm transition duration-200 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent';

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
                <button type="submit" className={`${control} font-medium hover:bg-sunk`}>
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
