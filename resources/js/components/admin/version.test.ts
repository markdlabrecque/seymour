import { expect, test } from 'vite-plus/test';

import { seenAfterPublication } from './version';
import type { Entry } from '@/components/fields/schema';

// Issue #84: publishing then saving in one window is never refused, and an older window can't
// silently undo a newer save by publishing or unpublishing first.
function entry(updatedAt: string, title: string): Entry {
    return {
        id: 3,
        values: { title, tags: [{ id: 1, name: 'orchard' }] },
        publicUrl: '/articles/autumn-list',
        previewUrl: null,
        publication: null,
        updatedAt,
    };
}

const seen = {
    version: '2026-12-16T18:00:00.000001Z',
    values: { title: 'Autumn list', tags: [{ id: 1, name: 'orchard' }] },
};

test('publishing the copy the window holds moves its version', () => {
    const after = seenAfterPublication(seen, entry('2026-12-16T18:05:00.000002Z', 'Autumn list'));

    expect(after.version).toBe('2026-12-16T18:05:00.000002Z');
});

test('publishing a copy another window changed keeps the older version', () => {
    const after = seenAfterPublication(seen, entry('2026-12-16T18:05:00.000002Z', 'Autumn reading'));

    expect(after.version).toBe('2026-12-16T18:00:00.000001Z');
});
