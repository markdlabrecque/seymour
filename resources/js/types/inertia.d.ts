import '@inertiajs/core';

export interface SharedUser {
    id: number;
    name: string;
    email: string;
}

export interface AdminNavLink {
    label: string;
    href: string;
}

export interface SiteNavLink {
    label: string;
    href: string;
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
            /** Present only on an editor's preview of a public page. */
            preview?: { editUrl: string };
            /** The shown entry's edit form, only for signed-in editors on a public article or page. */
            editUrl?: string;
        };
    }
}
