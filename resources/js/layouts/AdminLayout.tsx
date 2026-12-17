import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { browserStorage, clearDrafts } from '@/components/admin/drafts';
import { backupWarning } from '@/lib/backup';

export default function AdminLayout({ children }: { children: ReactNode }) {
    const { name, auth, status, adminNav, backup } = usePage().props;
    const [beforeCommand, afterCommand] = backupWarning(backup)?.split('scripts/backup') ?? [];

    return (
        <div className="min-h-screen bg-zinc-50 text-zinc-900">
            <header className="border-b border-zinc-200 bg-white">
                <nav
                    aria-label="Admin"
                    className="mx-auto flex max-w-4xl flex-wrap items-center justify-between gap-3 px-4 py-3 sm:px-6"
                >
                    <div className="flex min-w-0 flex-wrap items-center gap-x-5 gap-y-1">
                        <Link href="/admin" className="min-w-0 font-semibold tracking-tight break-words">
                            {name} admin
                        </Link>
                        {adminNav?.map((link) => (
                            <Link
                                key={link.href}
                                href={link.href}
                                className="text-sm text-zinc-600 hover:text-zinc-900"
                            >
                                {link.label}
                            </Link>
                        ))}
                        <Link href="/articles" className="text-sm text-zinc-600 hover:text-zinc-900">
                            View site
                        </Link>
                    </div>
                    <div className="flex items-center gap-3 text-sm">
                        {auth.user && (
                            <Link href="/admin/account" className="text-zinc-600 hover:text-zinc-900">
                                {auth.user.name}
                            </Link>
                        )}
                        <Link
                            href="/logout"
                            method="post"
                            as="button"
                            // Copies of unsaved writing go with the editor, once they are signed out.
                            onSuccess={() => {
                                if (auth.user) clearDrafts(browserStorage(), auth.user.id);
                            }}
                            className="rounded-md border border-zinc-300 px-3 py-1.5 font-medium hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900"
                        >
                            Sign out
                        </Link>
                    </div>
                </nav>
            </header>
            <main className="mx-auto max-w-4xl px-4 py-8 sm:px-6">
                {beforeCommand !== undefined && (
                    <output className="mb-6 block rounded-md border border-amber-300 bg-amber-50 px-4 py-2 text-sm text-amber-900">
                        {beforeCommand}
                        {afterCommand !== undefined && (
                            <>
                                <code className="font-mono">scripts/backup</code>
                                {afterCommand}
                            </>
                        )}
                    </output>
                )}
                {status && (
                    <output className="mb-6 block rounded-md border border-green-200 bg-green-50 px-4 py-2 text-sm text-green-900">
                        {status}
                    </output>
                )}
                {children}
            </main>
        </div>
    );
}
