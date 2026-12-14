import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

export default function SiteLayout({ children }: { children: ReactNode }) {
    const { siteNav } = usePage().props;

    return (
        <div className="min-h-screen bg-white text-zinc-900">
            <header className="border-b border-zinc-200">
                <nav className="mx-auto flex max-w-2xl items-center justify-between gap-6 px-4 py-4 sm:px-6">
                    <Link href="/articles" className="font-semibold tracking-tight">
                        Seymour
                    </Link>
                    <div className="flex flex-wrap justify-end gap-x-4 gap-y-1 text-sm">
                        <Link href="/articles" className="text-zinc-600 hover:text-zinc-900">
                            Articles
                        </Link>
                        {siteNav?.map((link) => (
                            <Link key={link.href} href={link.href} className="text-zinc-600 hover:text-zinc-900">
                                {link.label}
                            </Link>
                        ))}
                    </div>
                </nav>
            </header>
            <main className="mx-auto max-w-2xl px-4 py-10 sm:px-6">{children}</main>
        </div>
    );
}
