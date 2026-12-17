import { Link, router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import StatusBadge from '@/components/admin/StatusBadge';
import type { Publication } from '@/components/fields/schema';
import AdminLayout from '@/layouts/AdminLayout';

interface MenuItem {
    id: number;
    title: string;
    publication: Publication;
}

type Direction = 'up' | 'down';

const button =
    'rounded-md border border-zinc-300 bg-white px-3 py-1 text-sm font-medium hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900 aria-disabled:cursor-not-allowed aria-disabled:opacity-50 aria-disabled:hover:bg-white';

export default function Menu({ pages }: { pages: MenuItem[] }) {
    const buttons = useRef(new Map<string, HTMLButtonElement>());
    const moving = useRef<{ id: number; direction: Direction } | null>(null);
    const [notice, setNotice] = useState('');

    // After the move the page's buttons have new neighbours, so focus follows the page.
    useEffect(() => {
        const moved = moving.current;
        moving.current = null;
        const at = moved ? pages.findIndex((page) => page.id === moved.id) : -1;
        const page = pages[at];
        if (!moved || !page) return;

        const atEnd = moved.direction === 'up' ? at === 0 : at === pages.length - 1;
        const direction = atEnd ? (moved.direction === 'up' ? 'down' : 'up') : moved.direction;
        buttons.current.get(`${page.id}-${direction}`)?.focus();
        setNotice(`“${page.title}” moved to position ${at + 1} of ${pages.length}.`);
    }, [pages]);

    function move(page: MenuItem, direction: Direction) {
        moving.current = { id: page.id, direction };
        router.put(`/admin/pages/menu/${page.id}`, { direction }, { preserveScroll: true, preserveState: true });
    }

    return (
        <AdminLayout>
            <div className="flex flex-wrap items-center justify-between gap-3">
                <h1 className="text-2xl font-semibold tracking-tight">Menu</h1>
                <Link href="/admin/pages" className="text-sm text-zinc-700 underline underline-offset-4">
                    Back to pages
                </Link>
            </div>
            <p className="mt-2 text-sm text-zinc-600">
                Articles always comes first. The front page isn’t listed, because the site’s name links to it. Drafts
                take their place when they are published.
            </p>
            <output className="sr-only">{notice}</output>
            {pages.length === 0 ? (
                <p className="mt-6 text-zinc-600">
                    No pages are shown in navigation. Tick “Show in navigation” on a page to add it.
                </p>
            ) : (
                <ol className="mt-6 divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                    {pages.map((page, at) => (
                        <li key={page.id} className="flex flex-wrap items-center justify-between gap-2 px-4 py-3">
                            <div className="flex min-w-0 items-center gap-2">
                                <span className="font-medium break-words">{page.title}</span>
                                {page.publication.status !== 'published' && (
                                    <StatusBadge status={page.publication.status} />
                                )}
                            </div>
                            <div className="flex gap-2">
                                {(['up', 'down'] as const).map((direction) => {
                                    const atEnd = direction === 'up' ? at === 0 : at === pages.length - 1;
                                    const key = `${page.id}-${direction}`;
                                    return (
                                        <button
                                            key={direction}
                                            type="button"
                                            ref={(element) => {
                                                if (element) buttons.current.set(key, element);
                                                else buttons.current.delete(key);
                                            }}
                                            // Not `disabled`, which would drop focus from a page moved to an end.
                                            aria-disabled={atEnd}
                                            aria-label={`Move “${page.title}” ${direction}`}
                                            onClick={() => {
                                                if (!atEnd) move(page, direction);
                                            }}
                                            className={button}
                                        >
                                            Move {direction}
                                        </button>
                                    );
                                })}
                            </div>
                        </li>
                    ))}
                </ol>
            )}
        </AdminLayout>
    );
}
