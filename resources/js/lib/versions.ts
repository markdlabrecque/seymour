/** What kind of save kept a version of an entry. */
export type VersionKind = 'saved' | 'held' | 'published';

export const versionKinds: Record<VersionKind, string> = {
    saved: 'Saved',
    held: 'Held (not live)',
    published: 'Published',
};

/** Who saved a version; their account may have been deleted since. */
export function savedByName(name: string | null): string {
    return name ?? 'a deleted account';
}
