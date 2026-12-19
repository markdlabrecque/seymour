import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { browserStorage, clearDrafts } from '@/components/admin/drafts';
import PillNav from '@/components/admin/PillNav';
import { useAccent } from '@/lib/accents';
import { backupWarning } from '@/lib/backup';

export default function AdminLayout({ children }: { children: ReactNode }) {
    const { name, auth, status, adminNav, backup } = usePage().props;
    const [beforeCommand, afterCommand] = backupWarning(backup)?.split('scripts/backup') ?? [];

    const accent = useAccent(auth.user?.accent);

    return (
        <div data-accent={accent} className="admin min-h-screen">
            <header className="px-3 pt-3.5 sm:px-6">
                <nav
                    aria-label="Admin"
                    className="mx-auto flex w-max max-w-full flex-wrap items-center justify-between gap-x-4 gap-y-1 rounded-[28px] border border-line bg-surface px-2 py-1.5 pl-5 shadow-[0_8px_30px_-12px_rgb(10_50_40/0.3)] backdrop-blur-md sm:rounded-full"
                >
                    <Link
                        href="/admin"
                        className="flex min-w-0 items-center gap-2 font-semibold tracking-tight break-words"
                    >
                        <span
                            aria-hidden="true"
                            className="size-3 shrink-0 rounded-full bg-linear-to-br from-accent to-accent2"
                        />
                        {name} admin
                    </Link>
                    {adminNav && <PillNav links={adminNav} />}
                    <div className="flex items-center gap-1 text-sm">
                        <Link href="/articles" className="rounded-full px-3 py-1.5 text-muted hover:text-ink">
                            View site
                        </Link>
                        {auth.user && (
                            <Link
                                href="/admin/account"
                                className="flex items-center gap-2 rounded-full py-1 pr-3 pl-1 text-muted hover:text-ink"
                            >
                                <span
                                    aria-hidden="true"
                                    className="grid size-7 place-items-center rounded-full bg-accent-soft text-xs font-semibold text-accent"
                                >
                                    {auth.user.name.trim().charAt(0).toUpperCase()}
                                </span>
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
                            className="rounded-full border border-line px-3.5 py-1.5 font-medium transition duration-200 hover:bg-sunk active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
                        >
                            Sign out
                        </Link>
                    </div>
                </nav>
            </header>
            <main className="mx-auto max-w-4xl animate-rise px-4 py-8 sm:px-6">
                {beforeCommand !== undefined && (
                    <output className="mb-6 block rounded-2xl border border-warn/30 bg-warn-soft px-4 py-2 text-sm text-warn">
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
                    <output className="mb-6 block rounded-2xl border border-ok/30 bg-ok-soft px-4 py-2 text-sm text-ok">
                        {status}
                    </output>
                )}
                {children}
            </main>
        </div>
    );
}
