import { closeHistory } from '@tiptap/pm/history';
import type { Slice } from '@tiptap/pm/model';
import { Selection } from '@tiptap/pm/state';
import type { EditorView } from '@tiptap/pm/view';
import { Marked, type Token } from 'marked';

const markdown = new Marked({
    renderer: {
        // HTML written in a note is text to show, not markup.
        html: ({ text, block }) => (block ? `<p>${escape(text.trimEnd()).replaceAll('\n', '<br>')}</p>` : escape(text)),
        // The body has no checkboxes, so a task list keeps its marks as text.
        checkbox: ({ checked }) => (checked ? '[x] ' : '[ ] '),
    },
});

/**
 * The HTML for pasted plain text that holds a Markdown heading, list, quote, fence or link, or
 * `null` for any other text, which is pasted as it is.
 */
export function markdownToHtml(text: string): string | null {
    const tokens = markdown.lexer(text);
    let found = false;
    void markdown.walkTokens(tokens, (token) => {
        found ||= isMarkdown(token);
    });
    // A fence ends its last line with a newline, which would leave the block with an empty last line.
    return found ? markdown.parser(tokens).replaceAll('\n</code></pre>', '</code></pre>') : null;
}

function isMarkdown(token: Token): boolean {
    if (token.type === 'heading' || token.type === 'list' || token.type === 'blockquote') return true;
    // Indented text and bare addresses are common in prose, so only the written-out forms count.
    if (token.type === 'code') return /^ {0,3}(```|~~~)/.test(token.raw);
    return token.type === 'link' && token.raw.startsWith('[');
}

function escape(text: string): string {
    return text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
}

/**
 * Editor props that turn pasted Markdown into formatting, and keep a plain paste
 * (Ctrl+Shift+V) exactly as written.
 *
 * Both are inserted without the `paste` mark that ProseMirror puts on a transaction, because the
 * editor's paste rules act on that mark: they would format converted text a second time, and
 * take the backticks and asterisks out of text that was to stay plain.
 */
export function textPaste() {
    let plain = false;
    // Set while ProseMirror parses the converted HTML, to take the result instead of inserting it.
    let capture: ((slice: Slice) => void) | null = null;

    return {
        /** ProseMirror says here whether Shift was held, before it calls `handlePaste`. */
        transformPastedText(text: string, asPlain: boolean) {
            plain = asPlain;
            return text;
        },
        handlePaste(view: EditorView, event: ClipboardEvent, slice: Slice): boolean {
            if (capture) {
                capture(slice);
                return true;
            }
            const asPlain = plain;
            plain = false;

            // ProseMirror reports a paste into a code block as plain too.
            if (asPlain) {
                view.dispatch(view.state.tr.replaceSelection(slice).scrollIntoView());
                return true;
            }

            if (view.state.selection.$from.marks().some((mark) => mark.type.spec.code)) return false;

            const data = event.clipboardData;
            if (!data || data.getData('text/html')) return false;
            const html = markdownToHtml(data.getData('text/plain'));
            if (html === null) return false;

            // Through `pasteHTML`, so converted text is reshaped and parsed as pasted HTML is.
            let formatted: Slice | undefined;
            capture = (parsed) => {
                formatted = parsed;
            };
            try {
                view.pasteHTML(html);
            } finally {
                capture = null;
            }
            if (!formatted) return false;

            insertOverPlain(view, slice, formatted);
            return true;
        },
    };
}

/** Pastes the text as written and then swaps in the formatted version, so one undo returns the text. */
function insertOverPlain(view: EditorView, plain: Slice, formatted: Slice) {
    const selection = view.state.selection.toJSON() as unknown;
    const written = view.state.tr.replaceSelection(plain);
    view.dispatch(closeHistory(written));

    const swap = view.state.tr;
    for (let index = written.steps.length - 1; index >= 0; index--) {
        const step = written.steps[index];
        const before = written.docs[index];
        if (step && before) swap.step(step.invert(before));
    }
    swap.setSelection(Selection.fromJSON(swap.doc, selection)).replaceSelection(formatted);
    view.dispatch(closeHistory(swap).scrollIntoView());
}
