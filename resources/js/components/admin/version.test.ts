import { expect, test } from 'vite-plus/test';

import { heldNotice, seenAfterPublication } from './version';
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

// Issue #126: the form says it shows held edits only when it does.
test('a refused write does not claim the form shows the newer held edits', () => {
    const opened = { held: false, leftOut: [] };

    const notice = heldNotice(opened, seen, '2026-12-16T18:05:00.000002Z', { held: true, leftOut: [] });

    expect(notice.held).toBe(false);
});

test('a write the form made itself updates the notice', () => {
    const notice = heldNotice({ held: false, leftOut: [] }, seen, seen.version, { held: true, leftOut: [] });

    expect(notice.held).toBe(true);
});
