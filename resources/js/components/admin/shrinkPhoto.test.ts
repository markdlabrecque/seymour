// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import { fitted, JPEG_QUALITY, MAX_BYTES, resizedNotice, shrinkPhoto } from './shrinkPhoto';

/** What the fake canvas was asked to do, and what it answers. */
let drawn: { width: number; height: number } | null;
let encoded: { type: string; quality?: number } | null;
let decoded: { width: number; height: number; opaque: boolean } | 'unreadable';
let encodedSize: number;
let closed: number;

class FakeOffscreenCanvas {
    constructor(
        public width: number,
        public height: number,
    ) {}
    getContext() {
        const { width, height } = this;
        return {
            imageSmoothingEnabled: false,
            imageSmoothingQuality: 'low',
            drawImage(_image: unknown, _x: number, _y: number, w: number, h: number) {
                drawn = { width: w, height: h };
            },
            getImageData() {
                const data = new Uint8ClampedArray(width * height * 4).fill(255);
                if (decoded !== 'unreadable' && !decoded.opaque) data[7] = 0;
                return { data };
            },
        };
    }
    convertToBlob(options: { type: string; quality?: number }) {
        encoded = options;
        return Promise.resolve(new Blob([new Uint8Array(encodedSize)], { type: options.type }));
    }
}

const createImageBitmap = vi.fn(() => {
    if (decoded === 'unreadable') return Promise.reject(new DOMException('unreadable', 'InvalidStateError'));
    return Promise.resolve({ ...decoded, close: () => closed++ });
});

function photo(type: string, size: number, name = 'photo.jpg') {
    return new File([new Uint8Array(size)], name, { type, lastModified: 1_700_000_000_000 });
}

beforeEach(() => {
    drawn = null;
    encoded = null;
    encodedSize = 3 * 1024 * 1024;
    closed = 0;
    createImageBitmap.mockClear();
    vi.stubGlobal('OffscreenCanvas', FakeOffscreenCanvas);
    vi.stubGlobal('createImageBitmap', createImageBitmap);
});

afterEach(() => {
    vi.unstubAllGlobals();
});

describe('shrinkPhoto', () => {
    it('scales a large phone photo to 4096 pixels as JPEG, under its own name', async () => {
        decoded = { width: 8064, height: 6048, opaque: true };
        const original = photo('image/jpeg', MAX_BYTES + 1, 'IMG_0001.jpg');

        const result = await shrinkPhoto(original);

        expect(createImageBitmap).toHaveBeenCalledWith(original, { imageOrientation: 'from-image' });
        expect(drawn).toEqual({ width: 4096, height: 3072 });
        expect(encoded).toEqual({ type: 'image/jpeg', quality: JPEG_QUALITY });
        if (result === 'too-large') throw new Error('refused');
        expect(result.file.name).toBe('IMG_0001.jpg');
        expect(result.file.type).toBe('image/jpeg');
        expect(result.file.size).toBe(encodedSize);
        expect(result.file.lastModified).toBe(original.lastModified);
        expect(result.resized).toEqual({ from: [8064, 6048], to: [4096, 3072] });
        expect(closed).toBe(1);
    });

    it('sends a photo within the limits untouched', async () => {
        decoded = { width: 4000, height: 3000, opaque: true };
        const original = photo('image/jpeg', 5 * 1024 * 1024);

        const result = await shrinkPhoto(original);

        expect(result).toEqual({ file: original, resized: null });
        expect(result !== 'too-large' && result.file).toBe(original);
        expect(drawn).toBeNull();
        expect(closed).toBe(1);
    });

    it('keeps a transparent PNG over 40 megapixels as PNG', async () => {
        decoded = { width: 5000, height: 9000, opaque: false };

        const result = await shrinkPhoto(photo('image/png', 2 * 1024 * 1024, 'cut-out.png'));

        expect(drawn).toEqual({ width: 2276, height: 4096 });
        expect(encoded).toEqual({ type: 'image/png' });
        if (result === 'too-large') throw new Error('refused');
        expect(result.file.type).toBe('image/png');
        expect(result.file.name).toBe('cut-out.png');
    });

    it('keeps a transparent WebP as WebP', async () => {
        decoded = { width: 9000, height: 5000, opaque: false };

        await shrinkPhoto(photo('image/webp', MAX_BYTES + 1, 'cut-out.webp'));

        expect(encoded).toEqual({ type: 'image/webp', quality: JPEG_QUALITY });
    });

    it('writes an opaque large PNG as JPEG', async () => {
        decoded = { width: 8000, height: 6000, opaque: true };

        const result = await shrinkPhoto(photo('image/png', MAX_BYTES + 1, 'scan.png'));

        expect(encoded).toEqual({ type: 'image/jpeg', quality: JPEG_QUALITY });
        expect(result !== 'too-large' && result.file.type).toBe('image/jpeg');
    });

    it('uploads nothing when the smaller photo is still over 10 MB', async () => {
        decoded = { width: 8064, height: 6048, opaque: true };
        encodedSize = MAX_BYTES + 1;

        expect(await shrinkPhoto(photo('image/jpeg', 20 * 1024 * 1024))).toBe('too-large');
        expect(closed).toBe(1);
    });

    it('sends a picture the browser cannot read as it is', async () => {
        decoded = 'unreadable';
        const original = photo('image/jpeg', MAX_BYTES + 1);

        expect(await shrinkPhoto(original)).toEqual({ file: original, resized: null });
    });

    it('never decodes a GIF', async () => {
        decoded = { width: 8000, height: 6000, opaque: true };
        const original = photo('image/gif', MAX_BYTES + 1, 'animated.gif');

        expect(await shrinkPhoto(original)).toEqual({ file: original, resized: null });
        expect(createImageBitmap).not.toHaveBeenCalled();
    });
});

describe('fitted', () => {
    it('caps the longer side of a landscape or portrait picture', () => {
        expect(fitted(8064, 6048)).toEqual([4096, 3072]);
        expect(fitted(6048, 8064)).toEqual([3072, 4096]);
    });

    it('never upscales', () => {
        expect(fitted(2000, 1000)).toEqual([2000, 1000]);
    });
});

it('names the old and new size', () => {
    expect(resizedNotice({ from: [8064, 6048], to: [4096, 3072] })).toBe(
        'The photo was made smaller, from 8064 × 6048 to 4096 × 3072 pixels.',
    );
});
