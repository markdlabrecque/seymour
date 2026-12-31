import { Link } from '@inertiajs/react';

import Extract, { type Segment } from '@/components/Extract';
import Pagination, { type PageLink } from '@/components/Pagination';
import SiteLayout from '@/layouts/SiteLayout';

interface Result {
    type: 'Article' | 'Page';
    title: string;
    url: string;
    extract: Segment[];
}

interface Props {
    q: string | null;
    results: Result[];
    links: PageLink[];
}

export default function Search({ q, results, links }: Props) {
    return (
        <SiteLayout>
            <h1 className="text-3xl font-semibold tracking-tight">Search</h1>
            <search>
                {/* The browser submits it, so it asks the server with no script of ours in between. */}
                <form
                    // Following the header's link keeps this page mounted, so the key empties the box.
                    key={q ?? ''}
                    action="/search"
                    method="get"
                    className="mt-6 flex items-end gap-3"
                >
                    <div className="flex min-w-0 flex-1 flex-col gap-1">
                        <label htmlFor="q" className="text-sm font-medium">
                            Search articles and pages
                        </label>
                        <input id="q" name="q" type="search" defaultValue={q ?? ''} className={control} />
                    </div>
                    <button type="submit" className={`${control} font-medium hover:bg-zinc-100`}>
                        Search
                    </button>
                </form>
            </search>
            {q !== null &&
                (results.length === 0 ? (
                    <p className="mt-6 break-words text-zinc-600">
                        {links.length > 0 ? 'There is nothing on this page.' : `Nothing matches “${q}”.`}
                    </p>
                ) : (
                    <ul className="mt-6 divide-y divide-zinc-200">
                        {results.map((result) => (
                            <li key={result.url} className="py-5 break-words">
                                <p className="text-sm text-zinc-500">{result.type}</p>
                                <Link
                                    href={result.url}
                                    className="text-lg font-medium underline-offset-4 hover:underline"
                                >
                                    {result.title}
                                </Link>
                                <p className="mt-1 text-zinc-600">
                                    {isFragment(result) && '…'}
                                    <Extract segments={result.extract} />
                                    {isFragment(result) && '…'}
                                </p>
                            </li>
                        ))}
                    </ul>
                ))}
            <Pagination links={links} />
        </SiteLayout>
    );
}

/** Whether the extract is words cut from around a match, not the start of the text. */
function isFragment({ extract }: Result) {
    return extract.some((segment) => segment.marked);
}

const control =
    'rounded-md border border-zinc-300 bg-white px-3 py-2 text-base focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900';
