import type { BackupStatus } from '@/types/inertia';

/** The line every admin page shows when the backups need attention, or null when they don't. */
export function backupWarning(backup: BackupStatus | undefined): string | null {
    switch (backup?.state) {
        case 'old':
            return 'The last backup is more than two days old. Make one with scripts/backup.';
        case 'none':
            return 'No backup has been made yet. Make one with scripts/backup.';
        case 'unknown':
            return 'Seymour could not check the backup folder, so it cannot tell when the last backup was made.';
        default:
            return null;
    }
}
