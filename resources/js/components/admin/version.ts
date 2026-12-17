import { sameValues } from './drafts';
import type { Entry } from '@/components/fields/schema';

/** The stored copy this window's form started from: what its next save is checked against. */
export interface Seen {
    version: string;
    /** `null` when the window holds writing from an older version, whose values it never loaded. */
    values: Entry['values'] | null;
}

export function seenIn(entry: Entry): Seen {
    return { version: entry.updatedAt, values: entry.values };
}

/**
 * What this window has seen after publishing or unpublishing `entry`. That moves its version, but
 * loads nothing into the form: if another window changed the values first, the form is still behind,
 * and taking the new version would let its next save undo that change.
 */
export function seenAfterPublication(seen: Seen, entry: Entry): Seen {
    return sameValues(seen.values, entry.values) ? seenIn(entry) : seen;
}

/** What the edit page says about held edits. */
export interface HeldNotice {
    held: boolean;
    leftOut: string[];
}

/**
 * The notice for what this window's form holds. A refused write brings newer props without loading
 * them into the form, so they say nothing about it.
 */
export function heldNotice(shown: HeldNotice, seen: Seen, latest: string, now: HeldNotice): HeldNotice {
    return latest === seen.version ? now : shown;
}
