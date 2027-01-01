import '@inertiajs/core';
import type { VersionKind } from '@/lib/versions';

export interface SharedUser {
    id: number;
    name: string;
    email: string;
    /** The editor's colour combination, by name; null is the default. */
    accent: string | null;
}

export interface AdminNavLink {
    label: string;
    href: string;
}

export interface SiteNavLink {
    label: string;
    href: string;
}

/** When `scripts/backup` last finished; `madeAt` is its UTC time, null when there is none or it could not be checked. */
export interface BackupStatus {
    state: 'recent' | 'old' | 'none' | 'unknown';
    madeAt: string | null;
}

/** The earlier version of an entry that a page shows. */
export interface ShownVersion {
    kind: VersionKind;
    /** The editor's current name; null once their account is deleted. */
    savedBy: string | null;
    savedAt: string;
    historyUrl: string;
    /** Where the version is saved again, as a new version. */
    restoreUrl: string;
    /** The entry's version as this page loaded it, which a restore names. */
    updatedAt: string;
    /** What the version held that is not drawn, such as an image deleted since. */
    leftOut: string[];
}

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: {
            name: string;
            /** The site's IANA time zone (`SITE_TIMEZONE`), so server and browser show a moment on the same day. */
            timeZone: string;
            status: string | null;
            auth: { user: SharedUser | null };
            /** One link per content type, then the media library, for signed-in editors. */
            adminNav: AdminNavLink[] | null;
            /** Pages for the public header; absent on admin pages, null on a missed address. */
            siteNav?: SiteNavLink[] | null;
            /** Present only on a preview of a public page: an editor's, or a shared link's with `shared`, or an earlier version's with `version`. `editUrl` only for signed-in editors. */
            preview?: { editUrl?: string; held?: boolean; shared?: boolean; version?: ShownVersion };
            /** The shown entry's edit form, only for signed-in editors on a public article or page. */
            editUrl?: string;
            /** The newest finished backup, only on admin pages for signed-in editors. */
            backup?: BackupStatus;
        };
    }
}
