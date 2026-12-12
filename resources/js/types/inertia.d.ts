import '@inertiajs/core';

export interface SharedUser {
    name: string;
    email: string;
}

export interface AdminNavLink {
    label: string;
    href: string;
}

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: {
            name: string;
            status: string | null;
            auth: { user: SharedUser | null };
            /** One link per content type, for signed-in editors. */
            adminNav: AdminNavLink[] | null;
        };
    }
}
