import { mergeAttributes, Node, type AnyExtension, type JSONContent } from '@tiptap/core';
import { Fragment } from '@tiptap/pm/model';
import { NodeSelection, type EditorState, type Transaction } from '@tiptap/pm/state';
import Link from '@tiptap/extension-link';
import { OrderedList } from '@tiptap/extension-list';
import StarterKit from '@tiptap/starter-kit';

/** Mirrors `Caption::MAX_CHARS` in src/support/rich_text.rs. */
export const MAX_CAPTION = 300;

/**
 * An image from the media library, stored as its id and an optional caption. Its address and alt
 * text are read from the library, so only a figure this editor wrote is parsed back: a pasted
 * `<img>` never becomes one.
 */
export const ImageNode = Node.create({
    name: 'image',
    group: 'block',
    atom: true,
    selectable: true,
    draggable: true,

    addAttributes() {
        return {
            mediaId: {
                default: null,
                parseHTML: (element: HTMLElement) => Number(element.getAttribute('data-media-id')) || null,
                renderHTML: (attributes: { mediaId: number | null }) => ({ 'data-media-id': attributes.mediaId }),
            },
            caption: {
                default: null,
                parseHTML: (element: HTMLElement) => element.querySelector('figcaption')?.textContent || null,
                renderHTML: () => ({}),
            },
        };
    },

    parseHTML() {
        return [{ tag: 'figure[data-media-id]' }];
    },

    renderHTML({ node, HTMLAttributes }) {
        const caption = node.attrs['caption'] as string | null;
        return caption
            ? ['figure', mergeAttributes(HTMLAttributes), ['figcaption', caption]]
            : ['figure', mergeAttributes(HTMLAttributes)];
    },

    addKeyboardShortcuts() {
        const move = (direction: -1 | 1) => () => {
            const { state, view } = this.editor;
            const { selection } = state;
            if (!(selection instanceof NodeSelection) || selection.node.type.name !== this.name) return false;
            return moveBlock(state, selection.from, direction, (tr) => view.dispatch(tr));
        };
        return { 'Alt-ArrowUp': move(-1), 'Alt-ArrowDown': move(1) };
    },
});

/** Moves the block at `pos` past its neighbor before (-1) or after (1), keeping it selected. */
export function moveBlock(
    state: EditorState,
    pos: number,
    direction: -1 | 1,
    dispatch: (tr: Transaction) => void,
): boolean {
    const node = state.doc.nodeAt(pos);
    if (!node) return false;
    const $pos = state.doc.resolve(pos);
    const index = $pos.index();
    const neighbor = $pos.parent.maybeChild(index + direction);
    if (!neighbor) return false;

    const target = direction < 0 ? pos - neighbor.nodeSize : pos + neighbor.nodeSize;
    // A list item has to start with a paragraph.
    const children = $pos.parent.content.content.slice();
    children.splice(index, 1);
    children.splice(index + direction, 0, node);
    if (!$pos.parent.type.validContent(Fragment.from(children))) return false;

    const tr = state.tr.delete(pos, pos + node.nodeSize).insert(target, node);
    dispatch(tr.setSelection(NodeSelection.create(tr.doc, target)).scrollIntoView());
    return true;
}

/**
 * The document as `RichText` stores it, which leaves out an image's empty caption and a code
 * block's language that `CodeLanguage` would refuse, however it arrived.
 */
export function storedJson(node: JSONContent): JSONContent {
    const stored: JSONContent = { ...node };
    if (node.type === 'image' && node.attrs?.['caption'] == null) {
        stored.attrs = { mediaId: node.attrs?.['mediaId'] as unknown };
    }
    if (node.type === 'codeBlock') {
        const language: unknown = node.attrs?.['language'];
        stored.attrs = { language: typeof language === 'string' && isAllowedLanguage(language) ? language : null };
    }
    if (node.content) stored.content = node.content.map(storedJson);
    return stored;
}

/**
 * The editor's schema. It must produce only the JSON that `RichText` in src/support/rich_text.rs
 * accepts: scripts/rich-text-fixture.mjs regenerates tests/fixtures/rich-text-editor.json from
 * this list, and a Rust test decodes that file.
 */
export const richTextExtensions: AnyExtension[] = [
    StarterKit.configure({
        heading: { levels: [2, 3] },
        // Tab moves focus out of the editor, as it does elsewhere on the page.
        codeBlock: { enableTabIndentation: false },
        underline: false,
        link: false,
        orderedList: false,
    }),
    // TipTap adds a `type` attribute to ordered lists; the stored format keeps only `start`.
    OrderedList.extend({
        addAttributes() {
            return {
                start: {
                    default: 1,
                    parseHTML: (element: HTMLElement) => Number.parseInt(element.getAttribute('start') ?? '1', 10) || 1,
                },
            };
        },
    }),
    // TipTap adds `target`, `rel`, `class` and `title` to links; the stored format keeps only `href`.
    // With autolink on, TipTap also makes links inclusive, so text typed after a link joined it.
    Link.extend({
        inclusive() {
            return false;
        },
        addAttributes() {
            return {
                href: {
                    default: null,
                    parseHTML: (element: HTMLElement) => element.getAttribute('href'),
                },
            };
        },
    }).configure({
        openOnClick: false,
        autolink: true,
        defaultProtocol: 'https',
        HTMLAttributes: { target: null, rel: null, class: null },
        isAllowedUri: (url) => isAllowedHref(url),
        shouldAutoLink: (url) => isAllowedHref(url),
    }),
    ImageNode,
];

/** Mirrors `CodeLanguage` in src/support/rich_text.rs: 1 to 32 letters, digits, `+`, `#` or `-`. */
export function isAllowedLanguage(language: string): boolean {
    return /^[A-Za-z0-9+#-]{1,32}$/.test(language);
}

/** Mirrors `Href` in src/support/rich_text.rs: http(s), mailto or a path on this site. */
export function isAllowedHref(href: string): boolean {
    if (href.length === 0 || new TextEncoder().encode(href).length > 2048) return false;
    // oxlint-disable-next-line no-control-regex -- rejecting control characters is the point
    if (/[\u0000-\u001f\u007f-\u009f\\]/.test(href)) return false;

    const lower = href.toLowerCase();
    return (
        lower.startsWith('http://') ||
        lower.startsWith('https://') ||
        lower.startsWith('mailto:') ||
        (href.startsWith('/') && !href.startsWith('//'))
    );
}
