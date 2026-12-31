// @vitest-environment happy-dom
// GH-86: pasted headings, tables and images keep a shape the body has, and a paste about text is never
// taken for an upload.
import { Editor } from '@tiptap/core';
import { describe, expect, it } from 'vite-plus/test';

import { richTextExtensions, storedJson } from './extensions';
import { cleanPastedHtml, droppedImagesMessage, transferredFiles } from './paste';

/** The body an empty editor holds after `html` is pasted into it, as HTML. */
function paste(html: string) {
    let droppedImages = 0;
    const editor = new Editor({
        element: document.createElement('div'),
        extensions: richTextExtensions,
        editorProps: {
            transformPastedHTML: (pasted) => {
                const cleaned = cleanPastedHtml(pasted);
                droppedImages = cleaned.droppedImages;
                return cleaned.html;
            },
        },
    });
    editor.view.pasteHTML(html);
    const body = editor.getHTML();
    editor.destroy();
    return { body, droppedImages };
}

/** The stored body of an empty editor after `html` is pasted into it. */
function pasteJson(html: string) {
    const editor = new Editor({ element: document.createElement('div'), extensions: richTextExtensions });
    editor.view.pasteHTML(cleanPastedHtml(html).html);
    const body = storedJson(editor.getJSON()).content;
    editor.destroy();
    return body;
}

// As a spreadsheet puts a selection on the clipboard.
const sheet = `<html xmlns:x="urn:schemas-microsoft-com:office:excel"><head><meta charset="utf-8">
<style>td { border: 1px solid }</style></head><body>
<table border="0" cellpadding="0"><!--StartFragment-->
 <caption>Stock</caption>
 <tr height="20"><th>Name</th><th>Size</th></tr>
 <tr height="20">
  <td><p><span style="color:red"><b>Tom</b> &amp; Ann</span></p></td>
  <td>4<br>kg</td>
 </tr>
 <tr height="20"><td></td><td><a href="https://example.com/a">Only</a></td></tr>
<!--EndFragment--></table></body></html>`;

describe('pasting into the body', () => {
    it('moves headings to the levels the body has', () => {
        const { body } = paste('<h1>One</h1><h2>Two</h2><h3>Three</h3><h4>Four</h4><h5>Five</h5><h6>Six</h6>');

        expect(body).toBe('<h2>One</h2><h2>Two</h2><h3>Three</h3><h3>Four</h3><h3>Five</h3><h3>Six</h3><p></p>');
    });

    it('makes one paragraph of each table row, with the cells kept apart', () => {
        const { body } = paste(sheet);

        expect(body).toBe(
            '<p>Stock</p><p>Name | Size</p><p><strong>Tom</strong> &amp; Ann | 4 kg</p>' +
                '<p><a href="https://example.com/a">Only</a></p>',
        );
    });

    it('leaves images out and counts them', () => {
        const result = paste(
            '<p>One <img src="https://example.com/a.png" alt="A">two</p>' +
                '<figure><picture><source srcset="b.webp"><img src="b.png"></picture><figcaption>Bee</figcaption></figure>',
        );

        expect(result).toEqual({ body: '<p>One two</p><p>Bee</p>', droppedImages: 2 });
    });

    it('keeps a body image copied from the editor, with its caption', () => {
        const editor = new Editor({
            element: document.createElement('div'),
            extensions: richTextExtensions,
            content: '',
        });
        editor.view.pasteHTML(
            cleanPastedHtml('<figure data-media-id="7"><figcaption>The kettle</figcaption></figure>').html,
        );

        expect(storedJson(editor.getJSON()).content?.[0]).toEqual({
            type: 'image',
            attrs: { mediaId: 7, caption: 'The kettle' },
        });
        editor.destroy();
    });

    // GH-103
    it('keeps code from a page as one block, with its language and spacing', () => {
        expect(pasteJson('<pre><code class="language-js">if (a) {\n    x("&lt;script&gt;");\n}</code></pre>')).toEqual([
            {
                type: 'codeBlock',
                attrs: { language: 'js' },
                content: [{ type: 'text', text: 'if (a) {\n    x("<script>");\n}' }],
            },
            { type: 'paragraph' },
        ]);
    });

    it('keeps highlighted code broken with <br> as one block', () => {
        const html =
            '<pre class="highlight"><span class="k">let</span> a = 1;<br>  <span class="k">let</span> b;<br></pre>';

        expect(pasteJson(html)).toEqual([
            {
                type: 'codeBlock',
                attrs: { language: null },
                content: [{ type: 'text', text: 'let a = 1;\n  let b;\n' }],
            },
            { type: 'paragraph' },
        ]);
    });

    it('keeps inline code, strikethrough and dividers', () => {
        expect(pasteJson('<p><code>ls</code> <s>old</s> <del>gone</del></p><hr><p>End</p>')).toEqual([
            {
                type: 'paragraph',
                content: [
                    { type: 'text', marks: [{ type: 'code' }], text: 'ls' },
                    { type: 'text', text: ' ' },
                    { type: 'text', marks: [{ type: 'strike' }], text: 'old' },
                    { type: 'text', text: ' ' },
                    { type: 'text', marks: [{ type: 'strike' }], text: 'gone' },
                ],
            },
            { type: 'horizontalRule' },
            { type: 'paragraph', content: [{ type: 'text', text: 'End' }] },
        ]);
    });

    it('stores a language the body does not allow as none', () => {
        expect(pasteJson('<pre><code class="language-c.cpp">x</code></pre>')).toEqual([
            { type: 'codeBlock', attrs: { language: null }, content: [{ type: 'text', text: 'x' }] },
            { type: 'paragraph' },
        ]);
    });

    it('counts the images it left out', () => {
        expect(droppedImagesMessage(1)).toBe('1 image in the pasted text was left out. Add it with the Image button.');
        expect(droppedImagesMessage(3)).toBe(
            '3 images in the pasted text were left out. Add them with the Image button.',
        );
    });
});

describe('transferredFiles', () => {
    const picture = new File(['a'], 'image.png', { type: 'image/png' });
    const transfer = (data: Record<string, string>, files: File[] = [picture]) =>
        ({ files, getData: (type: string) => data[type] ?? '' }) as unknown as DataTransfer;

    it('leaves text that comes with a picture of itself to the editor', () => {
        expect(transferredFiles(transfer({ 'text/html': sheet, 'text/plain': 'Name\tSize' }))).toBeNull();
    });

    it('takes a screenshot, a picture copied from a page and a copied file', () => {
        expect(transferredFiles(transfer({}))).toEqual([picture]);
        const copied = '<meta charset=\'utf-8\'><img src="https://example.com/image.png">';
        expect(transferredFiles(transfer({ 'text/html': copied }))).toEqual([picture]);
        expect(transferredFiles(transfer({ 'text/plain': '/home/ada/Pictures/image.png' }))).toEqual([picture]);
    });

    it('is not about files when there are none', () => {
        expect(transferredFiles(transfer({ 'text/plain': 'Hello' }, []))).toBeNull();
        expect(transferredFiles(null)).toBeNull();
    });
});
