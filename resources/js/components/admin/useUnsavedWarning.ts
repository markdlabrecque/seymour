import { router } from '@inertiajs/react';
import { useEffect } from 'react';

const QUESTION = 'You have unsaved changes. Leave this page and lose them?';

const staying = new WeakSet<object>();

/** Visit options for a request that leaves the form on screen, so it goes without asking. */
export const keepsForm = {
    // Inertia hands this same object to the global `before` event, straight after.
    onBefore: (visit: object) => {
        staying.add(visit);
    },
};

// TypeScript 5.9's DOM types have no `window.navigation`, and older browsers lack it.
interface NavigationApi extends EventTarget {
    currentEntry: { index: number } | null;
}

let onHistory: ((event: PopStateEvent) => void) | undefined;

/**
 * Lets the warning hold Back and Forward. Call it before `createInertiaApp`: Inertia 3 has no
 * cancellable event for them and swaps the page from its own `popstate` listener. A window's
 * listeners run in the order they were added, capture or not, so only an earlier one can stop it.
 */
export function watchHistory() {
    if (typeof window !== 'undefined') window.addEventListener('popstate', (event) => onHistory?.(event));
}

/** While `unsaved` is true, asks before anything takes the page away. */
export function useUnsavedWarning(unsaved: boolean) {
    useEffect(() => {
        if (!unsaved) return;

        const { navigation } = window as Window & { navigation?: NavigationApi };
        let leftIndex: number | undefined;
        let returning = false;

        function onUnload(event: BeforeUnloadEvent) {
            event.preventDefault();
        }

        function onEntryChange(event: Event) {
            leftIndex = (event as Event & { from: { index: number } }).from.index;
        }

        function onPopState(event: PopStateEvent) {
            if (returning) {
                returning = false;
                event.stopImmediatePropagation();
                return;
            }
            // An entry without state is a jump within this page, which takes nothing away.
            if (event.state === null || window.confirm(QUESTION)) return;

            event.stopImmediatePropagation();
            const index = navigation?.currentEntry?.index;
            // Without the Navigation API the direction is unknown, and Back is the likely one.
            const steps = leftIndex === undefined || index === undefined ? 1 : leftIndex - index;
            returning = true;
            window.history.go(steps);
        }

        const stopVisits = router.on('before', (event) => {
            if (!staying.has(event.detail.visit) && !window.confirm(QUESTION)) event.preventDefault();
        });
        window.addEventListener('beforeunload', onUnload);
        onHistory = onPopState;
        navigation?.addEventListener('currententrychange', onEntryChange);

        return () => {
            stopVisits();
            window.removeEventListener('beforeunload', onUnload);
            onHistory = undefined;
            navigation?.removeEventListener('currententrychange', onEntryChange);
        };
    }, [unsaved]);
}
