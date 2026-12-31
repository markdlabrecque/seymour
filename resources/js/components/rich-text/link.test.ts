// @vitest-environment happy-dom
// GH-105: a link to an article or page is stored as its public address.
import { Editor, type JSONContent } from '@tiptap/core';
import { describe, expect, it, vi } from 'vite-plus/test';

import { richTextExtensions, storedJson } from './extensions';
import { isLinkSearch, linkShortcut, linkTo } from './link';

const linked = (text: string, href: string): JSONContent => ({
    type: 'text',
    text,
    marks: [{ type: 'link', attrs: { href } }],
});

function open(content: JSONContent[], extensions = richTextExtensions) {
    return new Editor({
        element: document.createElement('div'),
        extensions,
        content: { type: 'doc', content: [{ type: 'paragraph', content }] },
    });
}

const paragraph = (editor: Editor) => storedJson(editor.getJSON()).content?.[0]?.content;

describe('linkTo', () => {
    it('links only the selected words, leaving the text as it was', () => {
        const editor = open([{ type: 'text', text: 'Read about spring today' }]);
        editor.commands.setTextSelection({ from: 12, to: 18 });

        linkTo(editor, '/articles/spring', 'Spring garden');

        expect(paragraph(editor)).toEqual([
            { type: 'text', text: 'Read about ' },
            linked('spring', '/articles/spring'),
            { type: 'text', text: ' today' },
        ]);
        editor.destroy();
    });

    it('inserts the title as the link text when nothing is selected', () => {
        const editor = open([{ type: 'text', text: 'See ' }]);
        editor.commands.setTextSelection(5);

        linkTo(editor, '/articles/spring', 'Spring garden');

        expect(storedJson(editor.getJSON())).toEqual({
            type: 'doc',
            content: [
                {
                    type: 'paragraph',
                    content: [{ type: 'text', text: 'See ' }, linked('Spring garden', '/articles/spring')],
                },
            ],
        });
        editor.destroy();
    });

    it('changes the address of the link the cursor is in', () => {
        const editor = open([{ type: 'text', text: 'Go ' }, linked('there', '/old')]);
        editor.commands.setTextSelection(6);

        linkTo(editor, '/about', 'About us');

        expect(paragraph(editor)).toEqual([{ type: 'text', text: 'Go ' }, linked('there', '/about')]);
        editor.destroy();
    });
});

describe('isLinkSearch', () => {
    it('searches titles but not addresses', () => {
        // A scheme counts as an address even when unsafe, so Enter refuses it at once.
        for (const address of [
            'https://x',
            'http://x',
            'mailto:a@b',
            'javascript:alert(1)',
            '/about',
            '//cdn',
            '',
            '  ',
        ]) {
            expect(isLinkSearch(address)).toBe(false);
        }
        expect(isLinkSearch('garden')).toBe(true);
        expect(isLinkSearch(' Spring ')).toBe(true);
        expect(isLinkSearch('Re: spring')).toBe(true);
    });
});

describe('linkShortcut', () => {
    it('opens the link box on Mod-k', () => {
        const opened = vi.fn();
        const editor = open([{ type: 'text', text: 'Hi' }], [...richTextExtensions, linkShortcut(opened)]);
        const isMac = /Mac|iPhone|iPad/.test(navigator.platform);
        const event = new KeyboardEvent('keydown', { key: 'k', ctrlKey: !isMac, metaKey: isMac });

        const handled = editor.view.someProp('handleKeyDown', (handle) => handle(editor.view, event));

        expect(handled).toBe(true);
        expect(opened).toHaveBeenCalledOnce();
        editor.destroy();
    });
});
