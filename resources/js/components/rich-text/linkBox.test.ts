// @vitest-environment happy-dom
// GH-105: the link box is worked from the keyboard, and picks only what matches the typed title.
import type { Editor } from '@tiptap/core';
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import RichTextEditor from './RichTextEditor';

// The options route's rows, as `entry_options` lists them.
const ENTRIES = [
    {
        id: 2,
        title: 'Notes on autumn pruning',
        kind: 'Article',
        status: 'draft',
        url: '/articles/notes-on-autumn-pruning',
    },
    {
        id: 3,
        title: 'A week in the workshop',
        kind: 'Article',
        status: 'draft',
        url: '/articles/a-week-in-the-workshop',
    },
];

let root: Root;
let container: HTMLElement;

beforeEach(async () => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    vi.useFakeTimers();
    vi.stubGlobal('fetch', (address: string) => {
        const query = new URL(address, 'http://seymour.test').searchParams.get('q') ?? '';
        return Promise.resolve(Response.json(ENTRIES.filter((entry) => entry.title.toLowerCase().includes(query))));
    });
    container = document.body.appendChild(document.createElement('div'));
    root = createRoot(container);
    await act(async () => {
        root.render(
            createElement(RichTextEditor, {
                id: 'body',
                label: 'Body',
                value: { type: 'doc', content: [{ type: 'paragraph' }] },
                onChange: () => {},
                onLoad: () => {},
                libraryUrl: '/admin/media',
                linkOptionsUrls: ['/admin/articles/options'],
            }),
        );
        await vi.runAllTimersAsync();
    });
});

afterEach(async () => {
    await act(async () => root.unmount());
    container.remove();
    vi.useRealTimers();
    vi.unstubAllGlobals();
});

const textbox = () => container.querySelector<HTMLElement & { editor: Editor }>('.tiptap')!;
const field = () => container.querySelector<HTMLInputElement>('[role=combobox]');
const button = (name: string) => container.querySelector<HTMLButtonElement>(`button[aria-label=${name}]`)!;

async function press(target: Element, key: string, modifiers: KeyboardEventInit = {}) {
    await act(async () => {
        target.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...modifiers }));
    });
}

async function ctrlK() {
    const isMac = /Mac|iPhone|iPad/.test(navigator.platform);
    await press(textbox(), 'k', { ctrlKey: !isMac, metaKey: isMac });
}

async function type(value: string) {
    await act(async () => {
        // React tracks the input's value, so it has to be set past that tracking.
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(field(), value);
        field()!.dispatchEvent(new Event('input', { bubbles: true }));
    });
}

const searched = () =>
    act(async () => {
        await vi.runAllTimersAsync();
    });

describe('the link box', () => {
    it('does not pick an earlier match while the search for new text is pending', async () => {
        await ctrlK();
        await type('prun');
        await searched();

        await type('workshop');
        await press(field()!, 'Enter');
        expect(textbox().editor.getHTML()).toBe('<p></p>');

        await searched();
        await press(field()!, 'Enter');
        expect(textbox().editor.getText()).toBe('A week in the workshop');
    });

    it('keeps the first match when the list appears under a resting pointer', async () => {
        await ctrlK();
        await type('o');
        await searched();

        // A browser sends this, and no movement, to whatever appears under the pointer.
        await act(async () => {
            container
                .querySelectorAll('[role=option]')[1]!
                .dispatchEvent(new MouseEvent('mouseover', { bubbles: true }));
        });
        await press(field()!, 'Enter');

        expect(textbox().editor.getText()).toBe('Notes on autumn pruning');
    });

    it('takes focus back on Ctrl+K when it is already open', async () => {
        await ctrlK();
        act(() => textbox().focus());

        await ctrlK();

        expect(document.activeElement).toBe(field());
    });

    it('closes the image picker when Ctrl+K opens it', async () => {
        await act(async () => button('Image').click());

        await ctrlK();

        expect(button('Image').getAttribute('aria-pressed')).toBe('false');
        expect(field()).not.toBeNull();
    });
});
