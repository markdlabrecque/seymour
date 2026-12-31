import { describe, expect, it } from 'vite-plus/test';

import {
    clearDrafts,
    draftScope,
    readDrafts,
    removeDraft,
    sameValues,
    schemaFingerprint,
    writeDraft,
    type Draft,
} from './drafts';

/** The parts of the browser's storage that the copies use. */
class MemoryStorage implements Storage {
    private items = new Map<string, string>();
    get length() {
        return this.items.size;
    }
    key(index: number) {
        return [...this.items.keys()][index] ?? null;
    }
    getItem(key: string) {
        return this.items.get(key) ?? null;
    }
    setItem(key: string, value: string) {
        this.items.set(key, value);
    }
    removeItem(key: string) {
        this.items.delete(key);
    }
    clear() {
        this.items.clear();
    }
}

class FullStorage extends MemoryStorage {
    override setItem(): void {
        throw new DOMException('The quota has been exceeded.', 'QuotaExceededError');
    }
}

class BlockedStorage extends MemoryStorage {
    override get length(): number {
        throw new DOMException('The operation is insecure.', 'SecurityError');
    }
    override setItem(): void {
        throw new DOMException('The operation is insecure.', 'SecurityError');
    }
    override removeItem(): void {
        throw new DOMException('The operation is insecure.', 'SecurityError');
    }
}

// An article as the form holds it, with rich text, tags and image-and-text rows.
const values = {
    title: 'Winter reading list, second draft',
    body: { type: 'doc', content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Something long.' }] }] },
    tags: [{ id: 2, name: 'winter' }, 'reading'],
    image_texts: [{ image_id: 1, text: 'The hills stayed where they were.' }],
};

const draft = (savedAt: string): Draft => ({ schema: '1:title=text', savedAt, values });

// Issue #83: a browser copy per editor, type and entry, each New form with its own.
describe('browser copies of unsaved writing', () => {
    it('gives a copy back whole, newest first', () => {
        const storage = new MemoryStorage();
        const scope = draftScope(1, '/admin/articles/4');
        writeDraft(storage, `${scope}a`, draft('2026-12-16T09:00:00.000Z'));
        writeDraft(storage, `${scope}b`, draft('2026-12-16T10:00:00.000Z'));

        expect(readDrafts(storage, scope, '1:title=text')).toEqual([
            { key: `${scope}b`, draft: draft('2026-12-16T10:00:00.000Z') },
            { key: `${scope}a`, draft: draft('2026-12-16T09:00:00.000Z') },
        ]);
    });

    it.each([
        ['another editor', draftScope(2, '/admin/articles/4')],
        ['another type', draftScope(1, '/admin/pages/4')],
        ['another entry', draftScope(1, '/admin/articles/41')],
        ['a new entry', draftScope(1, '/admin/articles')],
    ])('never offers a copy to %s', (_, other) => {
        const storage = new MemoryStorage();
        writeDraft(storage, `${draftScope(1, '/admin/articles/4')}a`, draft('2026-12-16T09:00:00.000Z'));

        expect(readDrafts(storage, other, '1:title=text')).toEqual([]);
    });

    it('does not offer a copy made for other fields', () => {
        const storage = new MemoryStorage();
        const before = schemaFingerprint(1, [{ name: 'title', kind: 'text' }]);
        const after = schemaFingerprint(1, [
            { name: 'title', kind: 'text' },
            { name: 'tags', kind: 'tags' },
        ]);
        const scope = draftScope(1, '/admin/articles/4');
        writeDraft(storage, `${scope}a`, { ...draft('2026-12-16T09:00:00.000Z'), schema: before });

        expect(readDrafts(storage, scope, after)).toEqual([]);
        expect(readDrafts(storage, scope, schemaFingerprint(2, [{ name: 'title', kind: 'text' }]))).toEqual([]);
        expect(readDrafts(storage, scope, before)).toHaveLength(1);
    });

    it('removes one copy, or all of one editor on sign-out', () => {
        const storage = new MemoryStorage();
        const mine = draftScope(1, '/admin/articles/4');
        const theirs = draftScope(11, '/admin/articles/4');
        writeDraft(storage, `${mine}a`, draft('2026-12-16T09:00:00.000Z'));
        writeDraft(storage, `${mine}b`, draft('2026-12-16T10:00:00.000Z'));
        writeDraft(storage, `${draftScope(1, '/admin/pages')}c`, draft('2026-12-16T11:00:00.000Z'));
        writeDraft(storage, `${theirs}d`, draft('2026-12-16T12:00:00.000Z'));

        removeDraft(storage, `${mine}a`);
        expect(readDrafts(storage, mine, '1:title=text').map(({ key }) => key)).toEqual([`${mine}b`]);

        clearDrafts(storage, 1);
        expect(storage.length).toBe(1);
        expect(readDrafts(storage, theirs, '1:title=text')).toHaveLength(1);
    });

    it.each([
        ['full', new FullStorage()],
        ['blocked', new BlockedStorage()],
        ['absent', null],
    ])('lets editing go on when storage is %s', (_, storage) => {
        const scope = draftScope(1, '/admin/articles/4');

        expect(writeDraft(storage, `${scope}a`, draft('2026-12-16T09:00:00.000Z'))).toBe(false);
        expect(readDrafts(storage, scope, '1:title=text')).toEqual([]);
        expect(() => removeDraft(storage, `${scope}a`)).not.toThrow();
        expect(() => clearDrafts(storage, 1)).not.toThrow();
    });

    it('knows a copy of what is already saved, whatever order its keys are in', () => {
        const reordered = {
            tags: [{ name: 'winter', id: 2 }, 'reading'],
            image_texts: [{ text: 'The hills stayed where they were.', image_id: 1 }],
            body: values.body,
            title: values.title,
        };

        expect(sameValues(values, reordered)).toBe(true);
        expect(sameValues(values, { ...reordered, tags: ['reading', { id: 2, name: 'winter' }] })).toBe(false);
        expect(sameValues(values, { ...reordered, title: 'Winter reading list' })).toBe(false);
    });
});
