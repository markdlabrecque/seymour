import '@inertiajs/core';

export interface SharedUser {
    name: string;
    email: string;
}

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: {
            name: string;
            status: string | null;
            auth: { user: SharedUser | null };
        };
    }
}
