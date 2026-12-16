import { useSyncExternalStore } from 'react';

const format = new Intl.DateTimeFormat('en', { dateStyle: 'long', timeZone: 'UTC' });

/** Formats an RFC 3339 timestamp or a `YYYY-MM-DD` date from the server, the same way on every machine. */
export function formatDate(value: string): string {
    return format.format(new Date(value));
}

const unchanging = () => () => {};

/** The viewer's IANA time zone, and `null` while rendering on the server, which can't know it. */
export function useTimeZone(): string | null {
    return useSyncExternalStore(
        unchanging,
        () => Intl.DateTimeFormat().resolvedOptions().timeZone,
        () => null,
    );
}

/** Formats a timestamp as a date and time in the viewer's own zone. */
export function formatLocalTime(value: string): string {
    return new Intl.DateTimeFormat('en', {
        year: 'numeric',
        month: 'long',
        day: 'numeric',
        hour: 'numeric',
        minute: '2-digit',
        timeZoneName: 'short',
    }).format(new Date(value));
}
