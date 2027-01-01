import { Link } from '@inertiajs/react';

import type { ContentType } from '@/components/fields/schema';
import RestoreVersion from '@/components/RestoreVersion';
import Pagination, { type PageLink } from '@/components/Pagination';
import SavedAt from '@/components/SavedAt';
import AdminLayout from '@/layouts/AdminLayout';
import { savedByName, versionKinds, type VersionKind } from '@/lib/versions';

interface Version {
    id: number;
    kind: VersionKind;
    /** The editor's current name; null once their account is deleted. */
    savedBy: string | null;
    savedAt: string;
}

interface Props {
    contentType: ContentType;
    entry: { id: number; title: string };
    editUrl: string;
    historyUrl: string;
    /** The entry's version as this page loaded it, which a restore names. */
    updatedAt: string;
    /** Newest first. */
    versions: Version[];
    links: PageLink[];
}

const kindColors: Record<VersionKind, string> = {
    saved: 'bg-sunk text-muted',
    held: 'bg-warn-soft text-warn',
    published: 'bg-ok-soft text-ok',
};

export default function Versions({ contentType, entry, editUrl, historyUrl, updatedAt, versions, links }: Props) {
    return (
        <AdminLayout>
            <h1 className="text-2xl font-semibold tracking-tight">History</h1>
            <p className="mt-1 break-words text-muted">
                {contentType.label}: {entry.title}
            </p>
            <p className="mt-2">
                <Link href={editUrl} className="text-ink underline underline-offset-4">
                    Back to the editor
                </Link>
            </p>
            {versions.length === 0 ? (
                <p className="mt-6 text-muted">
                    {links.length > 0
                        ? 'There is nothing on this page.'
                        : `This ${contentType.label.toLowerCase()} has no earlier versions yet. Each save adds one.`}
                </p>
            ) : (
                <ul className="mt-6 grid gap-2.5">
                    {versions.map((version) => (
                        <li
                            key={version.id}
                            className="flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-line bg-surface px-4 py-3"
                        >
                            <div className="min-w-0">
                                <Link
                                    href={`${historyUrl}/${version.id}`}
                                    className="font-medium underline-offset-4 hover:underline"
                                >
                                    <SavedAt value={version.savedAt} />
                                </Link>
                                <p className="text-sm break-words text-muted">by {savedByName(version.savedBy)}</p>
                            </div>
                            <div className="flex items-start gap-3">
                                <span
                                    className={`rounded-full px-2.5 py-0.5 text-xs font-medium ${kindColors[version.kind]}`}
                                >
                                    {versionKinds[version.kind]}
                                </span>
                                <RestoreVersion url={`${historyUrl}/${version.id}/restore`} updatedAt={updatedAt} />
                            </div>
                        </li>
                    ))}
                </ul>
            )}
            <Pagination links={links} />
        </AdminLayout>
    );
}
