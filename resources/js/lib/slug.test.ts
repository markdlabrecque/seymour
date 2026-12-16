import { describe, expect, it } from 'vite-plus/test';

import { slugify } from './slug';

// Ticket 6 of SEYM-49's plan (issue #67): how a title becomes the slug a new entry is offered.
describe('slugify', () => {
    it.each([
        ['Café on the Hill!', 'cafe-on-the-hill'],
        ["  Crème brûlée -- the Baker's  way ", 'creme-brulee-the-baker-s-way'],
        ['Smørrebrød på Straße', 'smorrebrod-pa-strasse'],
        ['!?', ''],
    ])('turns %j into %j', (title, slug) => {
        expect(slugify(title, 255)).toBe(slug);
    });

    it.each([
        [12, 'one-two'],
        [13, 'one-two-three'],
        [2, 'on'],
    ])('cuts to %i characters at a hyphen', (limit, slug) => {
        expect(slugify('One two three', limit)).toBe(slug);
    });
});
