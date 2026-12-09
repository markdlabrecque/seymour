const format = new Intl.DateTimeFormat('en', { dateStyle: 'long', timeZone: 'UTC' });

/** Formats an RFC 3339 timestamp from the server as a date, the same way on every machine. */
export function formatDate(timestamp: string): string {
    return format.format(new Date(timestamp));
}
