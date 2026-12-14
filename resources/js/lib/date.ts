const format = new Intl.DateTimeFormat('en', { dateStyle: 'long', timeZone: 'UTC' });

/** Formats an RFC 3339 timestamp or a `YYYY-MM-DD` date from the server, the same way on every machine. */
export function formatDate(value: string): string {
    return format.format(new Date(value));
}
