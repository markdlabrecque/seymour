import { describe, expect, it } from 'vite-plus/test';

import { formatDate } from './date';

// GH-87: an evening article shows its own day in the site's zone.
describe('formatDate', () => {
    // 23:30 in New York is 04:30 the next morning in UTC.
    const lateEvening = '2026-11-05T23:30:00-05:00';

    it('shows a late evening moment on that day in a zone behind UTC', () => {
        expect(formatDate(lateEvening, 'America/New_York')).toBe('November 5, 2026');
    });

    it('shows the same moment on the next day in UTC', () => {
        expect(formatDate(lateEvening, 'UTC')).toBe('November 6, 2026');
        expect(formatDate('2026-11-06T04:30:00Z', 'UTC')).toBe('November 6, 2026');
    });

    it.each(['Pacific/Honolulu', 'UTC', 'Pacific/Kiritimati'])('shows a typed date as typed in %s', (zone) => {
        expect(formatDate('2026-10-20', zone)).toBe('October 20, 2026');
    });
});
