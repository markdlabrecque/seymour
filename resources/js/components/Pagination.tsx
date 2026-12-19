import { Link } from '@inertiajs/react';

/** One entry of the paginator's links: previous, the page numbers and gaps, then next. */
export interface PageLink {
    url: string | null;
    label: string;
    active: boolean;
}

const item = 'inline-flex min-w-9 items-center justify-center rounded-md px-3 py-1.5 admin:rounded-full';
const link = `${item} border border-zinc-300 bg-white hover:bg-zinc-100 admin:border-line admin:bg-surface admin:hover:bg-sunk focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900`;

/** Draws nothing for a list that fits on one page, which has no links. */
export default function Pagination({ links }: { links: PageLink[] }) {
    if (links.length === 0) return null;

    return (
        <nav aria-label="Pagination" className="mt-8">
            <ul className="flex flex-wrap items-center justify-center gap-1.5 text-sm">
                {links.map((entry, index) => {
                    // The paginator labels the two ends with HTML entities, so they are named here.
                    const end = index === 0 ? 'Previous' : index === links.length - 1 ? 'Next' : null;
                    const text = end ?? (entry.url === null ? '…' : entry.label);

                    return (
                        <li key={index}>
                            {entry.url === null ? (
                                <span className={`${item} text-zinc-400 admin:text-muted`}>{text}</span>
                            ) : (
                                <Link
                                    href={entry.url}
                                    aria-label={end ? `${end} page` : `Page ${entry.label}`}
                                    aria-current={entry.active ? 'page' : undefined}
                                    className={
                                        entry.active
                                            ? `${item} border border-zinc-900 bg-zinc-900 text-white admin:border-accent admin:bg-accent admin:text-accent-fg focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900`
                                            : link
                                    }
                                >
                                    {text}
                                </Link>
                            )}
                        </li>
                    );
                })}
            </ul>
        </nav>
    );
}
