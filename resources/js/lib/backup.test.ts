import { describe, expect, it } from 'vite-plus/test';

import { backupWarning } from './backup';

// GH-106: the line admin pages show about the last backup.
describe('backupWarning', () => {
    it('says nothing about a recent backup or a page without the prop', () => {
        expect(backupWarning({ state: 'recent', madeAt: '2026-12-17T08:00:00Z' })).toBeNull();
        expect(backupWarning(undefined)).toBeNull();
    });

    it.each([
        ['old', '2026-12-10T08:00:00Z', 'The last backup is more than two days old. Make one with scripts/backup.'],
        ['none', null, 'No backup has been made yet. Make one with scripts/backup.'],
        [
            'unknown',
            null,
            'Seymour could not check the backup folder, so it cannot tell when the last backup was made.',
        ],
    ] as const)('warns about %s backups', (state, madeAt, line) => {
        expect(backupWarning({ state, madeAt })).toBe(line);
    });
});
