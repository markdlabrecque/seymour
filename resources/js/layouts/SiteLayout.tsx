import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import RestoreVersion from '@/components/RestoreVersion';
import SavedAt from '@/components/SavedAt';
import { savedByName, versionKinds } from '@/lib/versions';
import type { ShownVersion } from '@/types/inertia';

interface Props {
    children: ReactNode;
    /** Leaves out the pages' links, for a screen that must not depend on them. */
    fixedLinksOnly?: boolean;
}

export default function SiteLayout({ children, fixedLinksOnly = false }: Props) {
    const { name, siteNav, preview, editUrl } = usePage().props;

    return (
        <div className="min-h-screen bg-white text-zinc-900">
            {preview && (
                <aside aria-label="Preview" className="border-b border-amber-300 bg-amber-50 text-sm text-amber-900">
                    <div className="mx-auto flex max-w-2xl flex-wrap items-center justify-between gap-x-6 gap-y-1 px-4 py-2 sm:px-6">
                        {preview.version ? <VersionNotice {...preview.version} /> : <p>{previewNotice(preview)}</p>}
                        {preview.editUrl && (
                            <Link href={preview.editUrl} className="font-medium underline underline-offset-4">
                                Back to editor
                            </Link>
                        )}
                    </div>
                </aside>
            )}
            <header className="border-b border-zinc-200">
                <nav className="mx-auto flex max-w-2xl min-w-0 items-center justify-between gap-6 px-4 py-4 sm:px-6">
                    <Link href="/" className="min-w-0 font-semibold tracking-tight break-words">
                        {name}
                    </Link>
                    <div className="flex flex-wrap justify-end gap-x-4 gap-y-1 text-sm">
                        <Link href="/articles" className="text-zinc-600 hover:text-zinc-900">
                            Articles
                        </Link>
                        {(fixedLinksOnly ? null : siteNav)?.map((link) => (
                            <Link key={link.href} href={link.href} className="text-zinc-600 hover:text-zinc-900">
                                {link.label}
                            </Link>
                        ))}
                        <Link href="/search" className="text-zinc-600 hover:text-zinc-900">
                            Search
                        </Link>
                        {editUrl && !preview && (
                            <Link href={editUrl} className="text-zinc-900 underline underline-offset-4">
                                Edit
                            </Link>
                        )}
                    </div>
                </nav>
            </header>
            <main className="mx-auto max-w-2xl px-4 py-10 sm:px-6">{children}</main>
        </div>
    );
}

function VersionNotice({ kind, savedBy, savedAt, historyUrl, restoreUrl, updatedAt, leftOut }: ShownVersion) {
    return (
        <>
            <div className="min-w-0 break-words">
                <p>
                    Version of <SavedAt value={savedAt} /> by {savedByName(savedBy)}. {versionKinds[kind]}.
                </p>
                {leftOut.length > 0 && (
                    <p>Left out, as it was deleted or can no longer be shown: {leftOut.join(', ')}.</p>
                )}
            </div>
            <RestoreVersion url={restoreUrl} updatedAt={updatedAt} />
            <Link href={historyUrl} className="font-medium underline underline-offset-4">
                Back to history
            </Link>
        </>
    );
}

function previewNotice({ held = false, shared = false }: { held?: boolean; shared?: boolean }) {
    if (shared) {
        return held
            ? 'Preview of edits not published yet: visitors still see the published version. Anyone with this link can see them.'
            : 'Preview of unpublished writing. Anyone with this link can see it.';
    }
    return held
        ? 'Preview of edits not published yet: visitors still see the published version. Only signed-in editors can see this.'
        : 'Preview: only signed-in editors can see this';
}
