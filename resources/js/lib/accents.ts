import { useSyncExternalStore } from 'react';

/** A colour combination. Its colours live in `app.css` under the same `data-accent` name. */
export interface Accent {
    value: string;
    label: string;
    colours: string;
}

/** `default` is the design's own colours and is stored as no choice. */
export const accents: Accent[] = [
    { value: 'default', label: 'Default', colours: 'Teal and blue' },
    { value: 'dusk', label: 'Dusk', colours: 'Violet and rose' },
    { value: 'ember', label: 'Ember', colours: 'Vermilion and gold' },
];

let pending: string | null = null;
const listeners = new Set<() => void>();

/** Shows a pick at once, before the server has saved it. `null` goes back to the saved choice. */
export function showAccent(value: string | null) {
    pending = value;
    listeners.forEach((listener) => listener());
}

function subscribe(listener: () => void) {
    listeners.add(listener);
    return () => listeners.delete(listener);
}

/** The combination the admin draws in: a pick being saved, else the editor's saved one. */
export function useAccent(saved: string | null | undefined): string {
    const picked = useSyncExternalStore(
        subscribe,
        () => pending,
        () => null,
    );

    return picked ?? saved ?? 'default';
}
