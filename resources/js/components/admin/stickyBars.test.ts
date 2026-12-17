import { describe, expect, it } from 'vite-plus/test';

import { isSaveShortcut, scrollToClear } from './stickyBars';

const keys = { key: 's', ctrlKey: false, metaKey: false, altKey: false, shiftKey: false };

// Issue #104: Ctrl+S or Cmd+S saves, and the caret stays clear of the toolbar and the Save bar.
describe('isSaveShortcut', () => {
    it.each([
        ['Ctrl+s', { ctrlKey: true }],
        ['Meta+s', { metaKey: true }],
        ['Ctrl+S', { key: 'S', ctrlKey: true }],
    ])('takes %s as save', (_, held) => {
        expect(isSaveShortcut({ ...keys, ...held })).toBe(true);
    });

    it.each([
        ['s', {}],
        ['Ctrl+Shift+S', { key: 'S', ctrlKey: true, shiftKey: true }],
        ['Ctrl+Alt+S', { ctrlKey: true, altKey: true }],
        ['Ctrl+d', { key: 'd', ctrlKey: true }],
    ])('does not take %s as save', (_, held) => {
        expect(isSaveShortcut({ ...keys, ...held })).toBe(false);
    });
});

describe('scrollToClear', () => {
    const insets = { top: 48, bottom: 64 };

    it('scrolls up to a caret under the top bar', () => {
        expect(scrollToClear({ top: 30, bottom: 50 }, 800, insets)).toBe(30 - 56);
    });

    it('scrolls down to a caret behind the bottom bar', () => {
        expect(scrollToClear({ top: 740, bottom: 760 }, 800, insets)).toBe(760 - 728);
    });

    it('leaves a caret between the bars', () => {
        expect(scrollToClear({ top: 300, bottom: 320 }, 800, insets)).toBe(0);
    });

    it('clears a caret at 390 by 844 with both bars on two rows', () => {
        const tall = { top: 88, bottom: 112 };
        const caret = { top: 800, bottom: 824 };
        const delta = scrollToClear(caret, 844, tall);
        expect(caret.bottom - delta).toBeLessThanOrEqual(844 - tall.bottom);
        expect(caret.top - delta).toBeGreaterThanOrEqual(tall.top);
        expect(scrollToClear({ top: caret.top - delta, bottom: caret.bottom - delta }, 844, tall)).toBe(0);
    });
});
