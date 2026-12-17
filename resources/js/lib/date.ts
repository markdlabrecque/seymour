import { useSyncExternalStore } from 'react';

const plainDate = /^\d{4}-\d{2}-\d{2}$/;

/**
 * Formats a server date the same way on every machine. A timestamp shows its day in the site's
 * `timeZone`; a plain `YYYY-MM-DD` date, such as `updatedOn`, shows the day that was typed.
 */
export function formatDate(value: string, timeZone: string): string {
    // `new Date` reads a plain date as UTC midnight, so formatting it in UTC never shifts the day.
    const zone = plainDate.test(value) ? 'UTC' : timeZone;

    return new Intl.DateTimeFormat('en', { dateStyle: 'long', timeZone: zone }).format(new Date(value));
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
