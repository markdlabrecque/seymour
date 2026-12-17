// @vitest-environment happy-dom
// GH-122: a Markdown note pasted as plain text arrives formatted, one undo gives the text back, and
// Ctrl+Shift+V, code blocks and ordinary prose are left as written.
import { Editor, type JSONContent } from '@tiptap/core';
import { describe, expect, it } from 'vite-plus/test';

import { richTextExtensions, storedJson } from './extensions';
import { textPaste } from './markdown';
import { cleanPastedHtml } from './paste';

function open(content: JSONContent[] = [{ type: 'paragraph' }]) {
    const state = { droppedImages: 0 };
    const paste = textPaste();
    const editor = new Editor({
        element: document.createElement('div'),
        extensions: richTextExtensions,
        content: { type: 'doc', content },
        editorProps: {
            ...paste,
            transformPastedHTML: (html) => {
                const cleaned = cleanPastedHtml(html);
                state.droppedImages = cleaned.droppedImages;
                return cleaned.html;
            },
        },
    });
    return { editor, state };
}

/** Pastes as the browser does: a `paste` event, with Shift held on the key press before it if plain. */
function paste(editor: Editor, data: Record<string, string>, { shift = false } = {}) {
    editor.view.dom.dispatchEvent(new KeyboardEvent('keydown', { key: 'Shift', keyCode: shift ? 16 : 17 }));
    const clipboardData = new DataTransfer();
    for (const [type, value] of Object.entries(data)) clipboardData.setData(type, value);
    editor.view.dom.dispatchEvent(new ClipboardEvent('paste', { clipboardData, cancelable: true }));
    editor.view.dom.dispatchEvent(new KeyboardEvent('keyup', { key: 'Shift', keyCode: shift ? 16 : 17 }));
}

const stored = (editor: Editor) => storedJson(editor.getJSON()).content;

const note = [
    '# Trip notes',
    '',
    'Bring the **good** kettle.',
    '',
    '- tent',
    '    - pegs',
    '- [map](https://example.com/map)',
    '',
    '> Rain by Friday.',
    '',
    '```sh',
    'echo "**not bold**" `pwd`',
    '```',
].join('\n');

// The note's lines as a plain paste keeps them: a paragraph each, blank lines aside.
const written = note.split('\n').filter((line) => line !== '');

const text = (value: string, ...marks: NonNullable<JSONContent['marks']>) =>
    marks.length > 0 ? { type: 'text', marks, text: value } : { type: 'text', text: value };
const paragraph = (...content: JSONContent[]) => ({ type: 'paragraph', content });
const item = (...content: JSONContent[]) => ({ type: 'listItem', content });

const lines = (editor: Editor) => editor.getText({ blockSeparator: '\n' }).split('\n');

describe('pasting Markdown', () => {
    it('formats a title, bold text, a nested list, a link, a quote and a fence', () => {
        const { editor } = open();

        paste(editor, { 'text/plain': note });

        expect(stored(editor)).toEqual([
            { type: 'heading', attrs: { level: 2 }, content: [text('Trip notes')] },
            paragraph(text('Bring the '), text('good', { type: 'bold' }), text(' kettle.')),
            {
                type: 'bulletList',
                content: [
                    item(paragraph(text('tent')), { type: 'bulletList', content: [item(paragraph(text('pegs')))] }),
                    item(paragraph(text('map', { type: 'link', attrs: { href: 'https://example.com/map' } }))),
                ],
            },
            { type: 'blockquote', content: [paragraph(text('Rain by Friday.'))] },
            { type: 'codeBlock', attrs: { language: 'sh' }, content: [text('echo "**not bold**" `pwd`')] },
            { type: 'paragraph' },
        ]);
        editor.destroy();
    });

    it('gives the text back on one undo, and nothing but it on Ctrl+Shift+V', () => {
        const { editor } = open();

        paste(editor, { 'text/plain': note });
        editor.commands.undo();
        expect(lines(editor)).toEqual(written);
        editor.commands.undo();
        expect(editor.getText()).toBe('');

        paste(editor, { 'text/plain': note }, { shift: true });
        expect(lines(editor)).toEqual(written);
        editor.destroy();
    });

    it('keeps the text around the paste through undo', () => {
        const { editor } = open([paragraph(text('Before cut after'))]);
        editor.commands.setTextSelection({ from: 8, to: 12 });

        paste(editor, { 'text/plain': '[here](/about) ' });
        expect(stored(editor)?.[0]?.content?.map((node) => node.text)).toEqual(['Before ', 'here', 'after']);
        editor.commands.undo();
        expect(editor.getText()).toBe('Before [here](/about) after');
        editor.commands.undo();
        expect(editor.getText()).toBe('Before cut after');
        editor.destroy();
    });

    // The editor's own paste rules would take these for code and strikethrough.
    it('does not format converted text a second time', () => {
        const { editor } = open();

        paste(editor, { 'text/plain': '# Signs\n\nType \\`ls\\` and \\~\\~x\\~\\~ as they are.' });

        expect(stored(editor)?.[1]).toEqual(paragraph(text('Type `ls` and ~~x~~ as they are.')));
        editor.destroy();
    });

    // Converting would join the two lines, which shows that these are not taken for Markdown.
    it.each(['Multiply 3 * 4', 'She lives in flat #4, upstairs.', 'See https://example.com/a today.', '    indented'])(
        'leaves prose as it is: %s',
        (line) => {
            const { editor } = open();

            paste(editor, { 'text/plain': `${line}\nand carry on.` });

            expect(lines(editor)).toEqual([line, 'and carry on.']);
            editor.destroy();
        },
    );

    it('keeps the words of a javascript: link and drops the link', () => {
        const { editor } = open();

        paste(editor, { 'text/plain': '- [run me](javascript:alert(1))' });

        expect(stored(editor)?.[0]).toEqual({ type: 'bulletList', content: [item(paragraph(text('run me')))] });
        editor.destroy();
    });

    it('shows HTML in the text as text', () => {
        const { editor } = open();

        paste(editor, { 'text/plain': '# Tags\n\n<div onclick="x()">hi</div>\n\nUse <b>this</b> & that.' });

        expect(stored(editor)?.slice(1, 3)).toEqual([
            paragraph(text('<div onclick="x()">hi</div>')),
            paragraph(text('Use <b>this</b> & that.')),
        ]);
        editor.destroy();
    });

    it('leaves out a picture named by address and counts it', () => {
        const { editor, state } = open();

        paste(editor, { 'text/plain': '## Kettle\n\n![steam](https://example.com/k.png)' });

        expect(state.droppedImages).toBe(1);
        expect(stored(editor)?.map((node) => node.type)).not.toContain('image');
        editor.destroy();
    });

    it('keeps the marks of a task list as text', () => {
        const { editor } = open();

        paste(editor, { 'text/plain': '- [ ] pack\n- [x] book' });

        expect(lines(editor).filter(Boolean)).toEqual(['[ ] pack', '[x] book']);
        editor.destroy();
    });

    it('converts nothing inside a code block', () => {
        const { editor } = open([{ type: 'codeBlock', attrs: { language: null } }]);
        editor.commands.setTextSelection(1);

        paste(editor, { 'text/plain': '# title\n- item' });

        expect(stored(editor)?.[0]).toEqual({
            type: 'codeBlock',
            attrs: { language: null },
            content: [text('# title\n- item')],
        });
        editor.destroy();
    });

    it('converts nothing inside inline code', () => {
        const { editor } = open([paragraph(text('run me', { type: 'code' }))]);
        editor.commands.setTextSelection(4);

        paste(editor, { 'text/plain': '# title' });

        expect(stored(editor)?.map((node) => node.type)).toEqual(['paragraph']);
        expect(editor.getText()).toBe('run# title me');
        editor.destroy();
    });

    it('leaves a paste that comes with HTML to the HTML', () => {
        const { editor } = open();

        paste(editor, { 'text/plain': '# Title', 'text/html': '<p># Title</p>' });

        expect(stored(editor)).toEqual([paragraph(text('# Title'))]);
        editor.destroy();
    });
});
