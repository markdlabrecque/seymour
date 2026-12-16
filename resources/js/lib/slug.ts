// Letters that Unicode doesn't split into a base letter and an accent.
const unsplit: Record<string, string> = {
    æ: 'ae',
    ð: 'd',
    đ: 'd',
    ł: 'l',
    ø: 'o',
    œ: 'oe',
    ß: 'ss',
    þ: 'th',
};

/** The address `text` suggests, in the shape the server accepts, or `''` when nothing in it can be used. */
export function slugify(text: string, maxLength: number): string {
    const slug = text
        .toLowerCase()
        .normalize('NFD')
        .replace(/\p{M}/gu, '')
        .replace(/[æðđłøœßþ]/g, (letter) => unsplit[letter] ?? letter)
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-|-$/g, '');

    if (slug.length <= maxLength) return slug;

    // One character past the limit, so a word that ends exactly at the limit is kept.
    const end = slug.slice(0, maxLength + 1).lastIndexOf('-');
    return slug.slice(0, end > 0 ? end : maxLength);
}
