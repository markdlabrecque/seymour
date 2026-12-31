import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vite-plus/test';

// GH-107: the site serves the faces it used before, as WOFF2, with the same character ranges.
const read = (path: string) => readFileSync(new URL(`../../../${path}`, import.meta.url), 'utf8');

const declaration = (rule: string, property: string) => new RegExp(`${property}:\\s*([^;]+);`).exec(rule)?.[1];

const rules = read('resources/css/fonts.css').match(/@font-face\s*\{[^}]*\}/g) ?? [];

const faces = rules.map((rule) => {
    const src = declaration(rule, 'src') ?? '';
    const [, font = '', file = ''] = /url\('@fontsource\/([^/]+)\/files\/([^']+)\.woff2'\)/.exec(src) ?? [];
    return { rule, src, font, file };
});

describe('fonts.css', () => {
    it('declares every weight and style in both character subsets', () => {
        const names = ['sans-400-normal', 'sans-500-normal', 'sans-600-normal', 'serif-400-normal', 'serif-400-italic'];
        const expected = names.flatMap((name) => {
            const [family, weight, style] = name.split('-');
            return ['latin', 'latin-ext'].map((subset) => `instrument-${family}-${subset}-${weight}-${style}`);
        });

        expect(faces.map((face) => face.file).sort()).toEqual(expected.sort());
    });

    it.each(faces)('$file matches its name, swaps in, and keeps its character range', ({ rule, src, font, file }) => {
        const [, family = '', weight, style] = /^instrument-(sans|serif)-.*-(\d+)-(normal|italic)$/.exec(file) ?? [];
        expect(declaration(rule, 'font-family')).toBe(family === 'sans' ? "'Instrument Sans'" : "'Instrument Serif'");
        expect(declaration(rule, 'font-weight')).toBe(weight);
        expect(declaration(rule, 'font-style')).toBe(style);
        expect(declaration(rule, 'font-display')).toBe('swap');
        expect(src).toBe(`url('@fontsource/${font}/files/${file}.woff2') format('woff2')`);
        expect(
            existsSync(new URL(`../../../node_modules/@fontsource/${font}/files/${file}.woff2`, import.meta.url)),
        ).toBe(true);

        // The package's own stylesheet cuts the same ranges as the service the site used before.
        const packaged = read(`node_modules/@fontsource/${font}/${weight}${style === 'italic' ? '-italic' : ''}.css`);
        const original = packaged.split(`/* ${file} */`)[1]?.split('}')[0] ?? '';
        const range = (css: string) => declaration(css, 'unicode-range')?.replace(/\s/g, '');
        expect(range(rule)).toBe(range(original));
    });
});
