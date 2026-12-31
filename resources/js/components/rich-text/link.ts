import { Extension, type Editor } from '@tiptap/core';

/**
 * Links the selection, or the link the cursor is in, to `href`. With nothing selected outside a
 * link, `title` is inserted as the link's text.
 */
export function linkTo(editor: Editor, href: string, title?: string) {
    const chain = editor.chain().focus();
    if (title && editor.state.selection.empty && !editor.isActive('link')) {
        chain.insertContent({ type: 'text', text: title, marks: [{ type: 'link', attrs: { href } }] }).run();
    } else {
        chain.extendMarkRange('link').setLink({ href }).run();
    }
}

/** Whether the link box's text is a title to search for rather than the start of an address. */
export function isLinkSearch(value: string): boolean {
    const trimmed = value.trim();
    // A colon followed by a space is a title such as "Re: spring", not a scheme.
    return trimmed.length > 0 && !/^(\/|[a-z][a-z0-9+.-]*:(?!\s))/i.test(trimmed);
}

/** Opens the link box on Ctrl+K or Cmd+K, instead of the browser's search. */
export function linkShortcut(open: () => void) {
    return Extension.create({
        name: 'linkShortcut',
        addKeyboardShortcuts: () => ({
            'Mod-k': () => {
                open();
                return true;
            },
        }),
    });
}
