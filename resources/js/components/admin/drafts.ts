import { useEffect, useState } from 'react';

import type { FieldSchema } from '@/components/fields/schema';
import type { FieldValues } from '@/components/fields/types';

// A copy's key is `seymour:draft:<editor>:<address the form saves to>:<form>`. The last part is new
// for every open form, so that no form ever writes over writing another one left behind.
const PREFIX = 'seymour:draft:';
const WRITE_AFTER_MS = 1000;

export interface Draft {
    schema: string;
    savedAt: string;
    values: FieldValues;
    /** The stored entry's version that the writing began from. A new entry has none. */
    version?: string;
}

export interface StoredDraft {
    key: string;
    draft: Draft;
}

export function draftScope(editor: number, savesTo: string): string {
    return `${PREFIX}${editor}:${savesTo}:`;
}

/** Changes whenever a copy's values would no longer fit the form's fields. */
export function schemaFingerprint(version: number, fields: Pick<FieldSchema, 'name' | 'kind'>[]): string {
    return `${version}:${fields.map(({ name, kind }) => `${name}=${kind}`).join(',')}`;
}

/** The browser's storage, or `null` where it is blocked: reading the property itself can throw. */
export function browserStorage(): Storage | null {
    try {
        return window.localStorage;
    } catch {
        return null;
    }
}

function storedKeys(storage: Storage, prefix: string): string[] {
    const keys = Array.from({ length: storage.length }, (_, index) => storage.key(index));
    return keys.filter((key): key is string => key !== null && key.startsWith(prefix));
}

/** The copies under `scope` made for this `schema`, newest first. */
export function readDrafts(storage: Storage | null, scope: string, schema: string): StoredDraft[] {
    const found: StoredDraft[] = [];
    try {
        if (!storage) return found;
        for (const key of storedKeys(storage, scope)) {
            const draft = parse(storage.getItem(key));
            if (draft?.schema === schema) found.push({ key, draft });
        }
    } catch {
        return [];
    }
    return found.sort((a, b) => b.draft.savedAt.localeCompare(a.draft.savedAt));
}

function parse(text: string | null): Draft | null {
    try {
        const draft = JSON.parse(text ?? 'null') as Partial<Draft> | null;
        return typeof draft?.savedAt === 'string' && typeof draft.values === 'object' ? (draft as Draft) : null;
    } catch {
        return null;
    }
}

/** Whether the copy was stored: a full or blocked storage must never stop the editing. */
export function writeDraft(storage: Storage | null, key: string, draft: Draft): boolean {
    try {
        if (!storage) return false;
        storage.setItem(key, JSON.stringify(draft));
        return true;
    } catch {
        return false;
    }
}

export function removeDraft(storage: Storage | null, key: string): void {
    try {
        storage?.removeItem(key);
    } catch {
        // Blocked storage holds no copy to remove.
    }
}

/** Removes every copy the editor has in this browser. */
export function clearDrafts(storage: Storage | null, editor: number): void {
    try {
        if (!storage) return;
        for (const key of storedKeys(storage, `${PREFIX}${editor}:`)) storage.removeItem(key);
    } catch {
        // Blocked storage holds no copy to remove.
    }
}

/** Whether two sets of field values are the same, whatever order their keys came in. */
export function sameValues(a: unknown, b: unknown): boolean {
    if (a === b) return true;
    if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) return false;

    const keys = Object.keys(a);
    return (
        keys.length === Object.keys(b).length &&
        keys.every((key) => sameValues((a as Record<string, unknown>)[key], (b as Record<string, unknown>)[key]))
    );
}

/** The keys of the forms open right now, in any tab. Browsers lack the lock API on plain HTTP. */
async function openForms(): Promise<Set<string | undefined>> {
    const locks = (navigator as Partial<Navigator>).locks;
    const held = locks ? (await locks.query()).held : undefined;
    return new Set(held?.map((lock) => lock.name));
}

interface Options {
    scope: string;
    schema: string;
    values: FieldValues;
    dirty: boolean;
    version: string | undefined;
}

/**
 * Keeps a browser copy of the form while it has unsaved changes, and finds a copy an earlier form
 * left behind. Nothing is ever applied here: the caller puts `offer` into the form when asked to.
 */
export function useDraft({ scope, schema, values, dirty, version }: Options) {
    const [{ key, prefix, opened }] = useState(() => ({
        prefix: scope,
        key: `${scope}${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`,
        opened: values,
    }));
    const [offer, setOffer] = useState<StoredDraft | null>(null);
    // Counts the copies dealt with, so that the next one is looked for.
    const [dealt, setDealt] = useState(0);

    // Held while this form is open, so that no other tab offers its copy as left behind.
    useEffect(() => {
        const locks = (navigator as Partial<Navigator>).locks;
        if (!locks) return;
        let release = () => {};
        const closed = new Promise<void>((resolve) => (release = resolve));
        void locks.request(key, () => closed);
        return () => release();
    }, [key]);

    useEffect(() => {
        let gone = false;
        void openForms().then((open) => {
            if (gone) return;
            const storage = browserStorage();
            const left = readDrafts(storage, prefix, schema).filter((stored) => {
                if (stored.key === key || open.has(stored.key)) return false;
                // A copy of what the entry already holds has nothing to give back.
                if (!sameValues(stored.draft.values, opened)) return true;
                removeDraft(storage, stored.key);
                return false;
            });
            setOffer(left[0] ?? null);
        });
        return () => {
            gone = true;
        };
    }, [key, prefix, schema, opened, dealt]);

    useEffect(() => {
        if (!dirty) {
            removeDraft(browserStorage(), key);
            return;
        }

        let pending = true;
        function write() {
            if (!pending) return;
            pending = false;
            writeDraft(browserStorage(), key, { schema, savedAt: new Date().toISOString(), values, version });
        }

        const timer = setTimeout(write, WRITE_AFTER_MS);
        // A tab closed within the wait still gets its last words.
        window.addEventListener('pagehide', write);
        return () => {
            clearTimeout(timer);
            window.removeEventListener('pagehide', write);
        };
    }, [key, schema, values, dirty, version]);

    return {
        offer,
        older: dealt > 0,
        /** The offered copy now lives in this form. */
        restored() {
            if (!offer) return;
            const storage = browserStorage();
            // The old copy goes only once its words are stored under this form.
            if (writeDraft(storage, key, offer.draft)) removeDraft(storage, offer.key);
            setOffer(null);
            setDealt((count) => count + 1);
        },
        discard() {
            if (!offer) return;
            removeDraft(browserStorage(), offer.key);
            setOffer(null);
            setDealt((count) => count + 1);
        },
        /** The server holds what was typed, so this form's copy goes. */
        saved() {
            removeDraft(browserStorage(), key);
        },
    };
}
