import type { AnyExtension } from '@tiptap/core';
import Link from '@tiptap/extension-link';
import { OrderedList } from '@tiptap/extension-list';
import StarterKit from '@tiptap/starter-kit';

/**
 * The editor's schema. It must produce only the JSON that `RichText` in src/support/rich_text.rs
 * accepts: scripts/rich-text-fixture.mjs regenerates tests/fixtures/rich-text-editor.json from
 * this list, and a Rust test decodes that file.
 */
export const richTextExtensions: AnyExtension[] = [
    StarterKit.configure({
        heading: { levels: [2, 3] },
        code: false,
        codeBlock: false,
        horizontalRule: false,
        strike: false,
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
];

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
