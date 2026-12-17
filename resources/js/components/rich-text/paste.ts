/** Elements that stay with their text when a table cell is flattened; every other element is unwrapped. */
const KEPT_IN_CELLS = 'a, b, strong, i, em, code, s, del, strike';

/**
 * Reshapes pasted HTML into what the body's schema keeps: headings at the two levels it has,
 * a paragraph per table row with its cells apart, and no images, which only come from the library.
 */
export function cleanPastedHtml(html: string): { html: string; droppedImages: number } {
    const document = parse(html);
    const { body } = document;

    const images = body.querySelectorAll('img');
    images.forEach((image) => image.remove());

    // Some pages break code lines with `<br>`, which would otherwise split the block.
    body.querySelectorAll('pre br').forEach((lineBreak) => lineBreak.replaceWith('\n'));

    body.querySelectorAll('h1').forEach((heading) => rename(document, heading, 'h2'));
    body.querySelectorAll('h4, h5, h6').forEach((heading) => rename(document, heading, 'h3'));

    // Innermost tables first, so that a table inside a cell is already paragraphs when its row is read.
    Array.from(body.querySelectorAll('table'))
        .reverse()
        .forEach((table) => table.replaceWith(...tableParagraphs(document, table)));

    return { html: body.innerHTML, droppedImages: images.length };
}

function parse(html: string): Document {
    return new DOMParser().parseFromString(html, 'text/html');
}

function rename(document: Document, element: Element, tag: string) {
    const renamed = document.createElement(tag);
    renamed.append(...element.childNodes);
    element.replaceWith(renamed);
}

function tableParagraphs(document: Document, table: HTMLTableElement): Element[] {
    const paragraphs: Element[] = [];
    const add = (cells: Element[]) => {
        const paragraph = document.createElement('p');
        for (const cell of cells) {
            flatten(document, cell);
            if (cell.textContent.trim() === '') continue;
            if (paragraph.hasChildNodes()) paragraph.append(' | ');
            paragraph.append(...cell.childNodes);
        }
        if (paragraph.hasChildNodes()) paragraphs.push(paragraph);
    };

    if (table.caption) add([table.caption]);
    for (const row of table.rows) add(Array.from(row.cells));

    return paragraphs;
}

/** Leaves only text and marks in a cell, with a space wherever a line or block ended. */
function flatten(document: Document, cell: Element) {
    for (const element of Array.from(cell.querySelectorAll('*')).reverse()) {
        if (element.matches(KEPT_IN_CELLS)) continue;
        const inline = element.matches('span, font, u, s, sub, sup, code');
        const gap = () => (inline ? [] : [document.createTextNode(' ')]);
        element.replaceWith(...gap(), ...element.childNodes, ...gap());
    }
    cell.normalize();
    // The line breaks and indentation between a cell's tags are not part of its text.
    const texts = document.createTreeWalker(cell, NodeFilter.SHOW_TEXT);
    while (texts.nextNode()) {
        const text = texts.currentNode as Text;
        text.data = text.data.replace(/[\t\n\r ]+/g, ' ');
    }
    const [first, last] = [cell.firstChild, cell.lastChild];
    if (first instanceof Text) first.data = first.data.trimStart();
    if (last instanceof Text) last.data = last.data.trimEnd();
}

/**
 * The files of a paste or drop that is about files, or `null` when it is about text. Spreadsheets
 * and word processors add a picture of the copied text beside it, which must not replace the text.
 */
export function transferredFiles(data: DataTransfer | null): File[] | null {
    const files = Array.from(data?.files ?? []);
    if (!data || files.length === 0) return null;

    const html = data.getData('text/html');
    const text = html ? parse(html).body.textContent : data.getData('text/plain');
    // A copied file brings its own name or path as its text.
    const name = text.trim().split('/').pop();
    return !name || files.some((file) => file.name === name) ? files : null;
}

/** The notice for images that a paste left out. */
export function droppedImagesMessage(count: number): string {
    return count === 1
        ? '1 image in the pasted text was left out. Add it with the Image button.'
        : `${count} images in the pasted text were left out. Add them with the Image button.`;
}
