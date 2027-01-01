import { usePage } from '@inertiajs/react';

import { formatDate, formatLocalTime, useTimeZone } from '@/lib/date';

/** When something was saved, to the minute in the viewer's zone; only the day while rendering on the server. */
export default function SavedAt({ value }: { value: string }) {
    const { timeZone } = usePage().props;
    const viewerTimeZone = useTimeZone();

    return <time dateTime={value}>{viewerTimeZone ? formatLocalTime(value) : formatDate(value, timeZone)}</time>;
}
