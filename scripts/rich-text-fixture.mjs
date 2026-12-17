// Writes tests/fixtures/rich-text-editor.json: a document using every node and mark the editor
// allows, serialized by the editor's own schema. A Rust test decodes it as RichText, so the
// editor config and the Rust types can't drift apart. With --check, fails if the file is stale.
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import { getSchema } from '@tiptap/core';

import { richTextExtensions, storedJson } from '../resources/js/components/rich-text/extensions.ts';

const fixture = fileURLToPath(new URL('../tests/fixtures/rich-text-editor.json', import.meta.url));
const schema = getSchema(richTextExtensions);

const { bold, italic, link, code, strike } = schema.marks;
const text = (value, marks = []) => schema.text(value, marks);
const paragraph = (...content) => schema.nodes.paragraph.create(null, content);
const item = (...content) => schema.nodes.listItem.create(null, content);

const doc = schema.nodes.doc.create(null, [
    schema.nodes.heading.create({ level: 2 }, [text('A heading')]),
    paragraph(
        text('Plain, '),
        text('bold', [bold.create()]),
        text(', '),
        text('italic', [italic.create()]),
        text(', '),
        text('both', [bold.create(), italic.create()]),
        schema.nodes.hardBreak.create(null, null, [bold.create()]),
        text('a site link', [link.create({ href: '/articles/hello' })]),
        text(' and '),
        text('an external one', [link.create({ href: 'https://example.com/?a=1&b=2' })]),
        schema.nodes.hardBreak.create(),
        text('mail', [link.create({ href: 'mailto:editor@example.com' }), italic.create()]),
    ),
    paragraph(
        text('Run '),
        text('npm <run> & build', [code.create()]),
        text(', not '),
        text('make', [strike.create()]),
        text(' or '),
        text('both', [bold.create(), strike.create()]),
    ),
    schema.nodes.horizontalRule.create(),
    schema.nodes.codeBlock.create({ language: 'rust' }, [text('fn main() {\n    println!("<script>&</script>");\n}')]),
    schema.nodes.codeBlock.create(null, [text('  plain\n\ntext')]),
    schema.nodes.heading.create({ level: 3 }, [text('A smaller heading')]),
    schema.nodes.bulletList.create(null, [
        item(paragraph(text('One'))),
        item(paragraph(text('Two')), schema.nodes.bulletList.create(null, [item(paragraph(text('Nested')))])),
    ]),
    schema.nodes.orderedList.create(null, [item(paragraph(text('First')))]),
    schema.nodes.orderedList.create({ start: 3 }, [item(paragraph(text('Third'))), item(paragraph(text('Fourth')))]),
    schema.nodes.image.create({ mediaId: 4, caption: 'A caption with "quotes" & <brackets>' }),
    schema.nodes.blockquote.create(null, [
        paragraph(text('Quoted')),
        schema.nodes.bulletList.create(null, [item(paragraph(text('Quoted item')))]),
        schema.nodes.image.create({ mediaId: 7 }),
    ]),
    paragraph(),
]);

doc.check();

const json = `${JSON.stringify(storedJson(doc.toJSON()), null, 4)}\n`;

if (process.argv.includes('--check')) {
    if (readFileSync(fixture, 'utf8') !== json) {
        console.error('tests/fixtures/rich-text-editor.json is stale; run `node scripts/rich-text-fixture.mjs`');
        process.exit(1);
    }
} else {
    writeFileSync(fixture, json);
}
