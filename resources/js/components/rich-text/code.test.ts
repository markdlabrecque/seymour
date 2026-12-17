// @vitest-environment happy-dom
// GH-103: code, strikethrough and dividers are typed as they are elsewhere, undone, and saved as `RichText` reads them.
import { Editor, type JSONContent } from '@tiptap/core';
import { describe, expect, it } from 'vite-plus/test';

import { isAllowedLanguage, richTextExtensions, storedJson } from './extensions';

function open(content: JSONContent[] = [{ type: 'paragraph' }]) {
    return new Editor({
        element: document.createElement('div'),
        extensions: richTextExtensions,
        content: { type: 'doc', content },
    });
}

/** Types `text` a character at a time, as the browser hands it to the editor's input rules. */
function type(editor: Editor, text: string) {
    for (const character of text) {
        const { from, to } = editor.state.selection;
        const handled = editor.view.someProp('handleTextInput', (handle) =>
            handle(editor.view, from, to, character, () => editor.state.tr.insertText(character, from, to)),
        );
        if (!handled) editor.view.dispatch(editor.state.tr.insertText(character, from, to));
    }
}

const stored = (editor: Editor) => storedJson(editor.getJSON()).content;

describe('typing code, strikethrough and dividers', () => {
    it('makes inline code from backticks, and undo puts them back', () => {
        const editor = open();

        type(editor, 'run `npm`');

        expect(stored(editor)).toEqual([
            {
                type: 'paragraph',
                content: [
                    { type: 'text', text: 'run ' },
                    { type: 'text', marks: [{ type: 'code' }], text: 'npm' },
                ],
            },
        ]);
        editor.commands.undo();
        expect(editor.getText()).toBe('run `npm`');
        editor.destroy();
    });

    it('strikes through text between double tildes, and undo puts them back', () => {
        const editor = open();

        type(editor, '~~old~~');

        expect(stored(editor)?.[0]?.content).toEqual([{ type: 'text', marks: [{ type: 'strike' }], text: 'old' }]);
        editor.commands.undo();
        expect(editor.getText()).toBe('~~old~~');
        editor.destroy();
    });

    it('starts a code block with a language from three backticks, and undo puts them back', () => {
        const editor = open();

        type(editor, '```rust ');
        expect(stored(editor)?.[0]).toEqual({ type: 'codeBlock', attrs: { language: 'rust' } });
        editor.commands.undo();
        expect(stored(editor)).toEqual([{ type: 'paragraph', content: [{ type: 'text', text: '```rust ' }] }]);
        editor.commands.redo();
        type(editor, '  let a = 1;');

        expect(stored(editor)).toEqual([
            { type: 'codeBlock', attrs: { language: 'rust' }, content: [{ type: 'text', text: '  let a = 1;' }] },
            { type: 'paragraph' },
        ]);
        editor.destroy();
    });

    it('draws a divider from three dashes, and undo puts them back', () => {
        const editor = open();

        type(editor, '---');

        expect(stored(editor)?.[0]).toEqual({ type: 'horizontalRule' });
        editor.commands.undo();
        expect(stored(editor)).toEqual([{ type: 'paragraph', content: [{ type: 'text', text: '---' }] }]);
        editor.destroy();
    });

    it('leaves Tab in a code block to the browser, so focus leaves the editor', () => {
        const editor = open([{ type: 'codeBlock', attrs: { language: null }, content: [{ type: 'text', text: 'x' }] }]);
        editor.commands.setTextSelection(2);
        const before = stored(editor);
        const event = new KeyboardEvent('keydown', { key: 'Tab' });

        const handled = editor.view.someProp('handleKeyDown', (handle) => handle(editor.view, event));

        expect(handled).toBeFalsy();
        expect(stored(editor)).toEqual(before);
        editor.destroy();
    });
});

describe('a stored code block', () => {
    it('keeps only a language RichText accepts', () => {
        expect(isAllowedLanguage('c++')).toBe(true);
        expect(isAllowedLanguage('c#')).toBe(true);
        expect(isAllowedLanguage('objective-c')).toBe(true);
        expect(isAllowedLanguage('c.cpp')).toBe(false);
        expect(isAllowedLanguage('')).toBe(false);
        expect(isAllowedLanguage('a'.repeat(33))).toBe(false);

        expect(storedJson({ type: 'codeBlock', attrs: { language: 'c.cpp' } })).toEqual({
            type: 'codeBlock',
            attrs: { language: null },
        });
    });

    it('opens again unchanged', () => {
        const body: JSONContent[] = [
            {
                type: 'paragraph',
                content: [
                    { type: 'text', marks: [{ type: 'code' }], text: 'a <b>' },
                    { type: 'text', text: ' and ' },
                    { type: 'text', marks: [{ type: 'strike' }], text: 'c' },
                ],
            },
            { type: 'horizontalRule' },
            { type: 'codeBlock', attrs: { language: 'sh' }, content: [{ type: 'text', text: '  one\n\ntwo' }] },
            { type: 'codeBlock', attrs: { language: null } },
        ];
        const editor = open(body);

        expect(stored(editor)).toEqual(body);
        editor.destroy();
    });
});
