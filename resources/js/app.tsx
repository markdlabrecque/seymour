import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

import { keepsForm, watchHistory } from '@/components/admin/useUnsavedWarning';

watchHistory();

// The entry forms answer a signed-out write themselves. Every other admin write goes to sign-in.
// The server-side render has no document for the router to listen on.
if (typeof window !== 'undefined') {
    router.on('httpException', (event) => {
        if (event.detail.response.status !== 401) return;
        event.preventDefault();
        window.location.assign('/login');
    });
}

void createInertiaApp({
    serverHead: true,
    progress: {
        color: '#F53003',
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload(keepsForm);
    });
}
