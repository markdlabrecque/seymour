import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

export default function SiteLayout({ children }: { children: ReactNode }) {
    return (
        <div className="min-h-screen bg-white text-zinc-900">
            <header className="border-b border-zinc-200">
                <nav className="mx-auto flex max-w-2xl items-center justify-between px-4 py-4 sm:px-6">
                    <Link href="/articles" className="font-semibold tracking-tight">
                        Seymour
                    </Link>
                    <Link href="/articles" className="text-sm text-zinc-600 hover:text-zinc-900">
                        Articles
                    </Link>
                </nav>
            </header>
            <main className="mx-auto max-w-2xl px-4 py-10 sm:px-6">{children}</main>
        </div>
    );
}
