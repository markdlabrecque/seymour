// @vitest-environment happy-dom
// GH-86: a body image is moved, undone and removed by keyboard.
import { Editor, type JSONContent } from '@tiptap/core';
import { describe, expect, it } from 'vite-plus/test';

import { richTextExtensions, storedJson } from './extensions';

const paragraph = (text: string): JSONContent => ({ type: 'paragraph', content: [{ type: 'text', text }] });
const image: JSONContent = { type: 'image', attrs: { mediaId: 7 } };

/** An editor with its image selected. */
function open(content: JSONContent[]) {
    const editor = new Editor({
        element: document.createElement('div'),
        extensions: richTextExtensions,
        content: { type: 'doc', content },
    });
    let at = -1;
    editor.state.doc.descendants((node, pos) => {
        if (node.type.name === 'image') at = pos;
    });
    editor.commands.setNodeSelection(at);
    return editor;
}

/** Presses a key as the browser delivers it to the editor. */
function press(editor: Editor, key: string, modifiers: KeyboardEventInit = {}) {
    const event = new KeyboardEvent('keydown', { key, ...modifiers });
    editor.view.someProp('handleKeyDown', (handle) => handle(editor.view, event));
}

const blocks = (editor: Editor) =>
    storedJson(editor.getJSON()).content?.map((node) => node.content?.[0]?.text ?? node.type);

describe('a selected body image', () => {
    it('moves a block at a time with Alt and the arrows, and undo puts it back', () => {
        const editor = open([paragraph('One'), image, paragraph('Two')]);

        press(editor, 'ArrowUp', { altKey: true });
        expect(blocks(editor)).toEqual(['image', 'One', 'Two']);
        press(editor, 'ArrowDown', { altKey: true });
        press(editor, 'ArrowDown', { altKey: true });
        expect(blocks(editor)).toEqual(['One', 'Two', 'image', 'paragraph']);
        editor.commands.undo();
        expect(blocks(editor)?.slice(0, 3)).toEqual(['One', 'image', 'Two']);
        editor.destroy();
    });

    it('is removed with Delete', () => {
        const editor = open([paragraph('One'), image, paragraph('Two')]);

        press(editor, 'Delete');

        expect(blocks(editor)).toEqual(['One', 'Two']);
        editor.destroy();
    });

    it('stays put where a list item would be left without its first paragraph', () => {
        const list: JSONContent = {
            type: 'bulletList',
            content: [{ type: 'listItem', content: [paragraph('Item'), image] }],
        };
        const editor = open([list]);
        const before = storedJson(editor.getJSON());

        press(editor, 'ArrowUp', { altKey: true });

        expect(storedJson(editor.getJSON())).toEqual(before);
        editor.destroy();
    });
});
