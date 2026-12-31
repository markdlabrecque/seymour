import { describe, expect, it } from 'vite-plus/test';

import { isAcceptedImage, uploadAccept } from './imageTypes';

// Issue #99: the picker offers `.heic` where it would hide it, and iPhones keep converting to JPEG.
describe('uploadAccept', () => {
    const web = 'image/jpeg,image/png,image/gif,image/webp,image/bmp';

    it.each([
        [
            'Firefox on Linux',
            'Mozilla/5.0 (X11; Linux x86_64; rv:146.0) Gecko/20100101 Firefox/146.0',
            0,
            `${web},.heic,.heif`,
        ],
        [
            'Safari on a Mac',
            'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15',
            0,
            `${web},.heic,.heif`,
        ],
        [
            'Safari on an iPhone',
            'Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1',
            5,
            web,
        ],
        [
            'Safari on an iPad',
            'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15',
            5,
            web,
        ],
    ])('for %s', (_, userAgent, maxTouchPoints, accept) => {
        expect(uploadAccept({ userAgent, maxTouchPoints })).toBe(accept);
    });
});

// Issue #99: a HEIC file can be pasted or dropped into body text too.
describe('isAcceptedImage', () => {
    it.each([
        ['IMG_0001.HEIC', 'image/heic', true],
        ['IMG_0001.HEIC', '', true],
        ['IMG_0001.heif', 'image/heif', true],
        ['photo.jpg', 'image/jpeg', true],
        ['drawing.svg', 'image/svg+xml', false],
        ['notes.heic.txt', '', false],
    ])('%s of type "%s": %s', (name, type, accepted) => {
        expect(isAcceptedImage({ name, type })).toBe(accepted);
    });
});
