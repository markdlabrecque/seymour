/** The server's limits, which a photo over either is shrunk to meet. */
export const MAX_BYTES = 10 * 1024 * 1024;
export const MAX_PIXELS = 40_000_000;
export const LONGEST_SIDE = 4096;
export const JPEG_QUALITY = 0.9;

const SHRINKABLE = ['image/jpeg', 'image/png', 'image/webp'];

export type Size = [width: number, height: number];

export interface Prepared {
    file: File;
    /** The sizes in pixels before and after, when the photo was made smaller. */
    resized: { from: Size; to: Size } | null;
}

/** The size that keeps the aspect ratio with the longer side at most `LONGEST_SIDE`, never larger than it was. */
export function fitted(width: number, height: number): Size {
    const scale = Math.min(1, LONGEST_SIDE / Math.max(width, height));
    return [Math.max(1, Math.round(width * scale)), Math.max(1, Math.round(height * scale))];
}

function hasTransparency(context: OffscreenCanvasRenderingContext2D, width: number, height: number) {
    const { data } = context.getImageData(0, 0, width, height);
    for (let alpha = 3; alpha < data.length; alpha += 4) {
        if ((data[alpha] ?? 255) < 255) return true;
    }
    return false;
}

/**
 * Scales a JPEG, PNG or WebP over the server's limits down to `LONGEST_SIDE`, upright and under its own name.
 * Anything else, or a picture the browser cannot read, comes back as it was for the server to judge.
 */
export async function shrinkPhoto(file: File): Promise<Prepared | 'too-large'> {
    const untouched = { file, resized: null };
    if (!SHRINKABLE.includes(file.type) || typeof OffscreenCanvas === 'undefined') return untouched;

    let bitmap: ImageBitmap;
    try {
        bitmap = await createImageBitmap(file, { imageOrientation: 'from-image' });
    } catch {
        return untouched;
    }

    try {
        const from: Size = [bitmap.width, bitmap.height];
        if (file.size <= MAX_BYTES && from[0] * from[1] <= MAX_PIXELS) return untouched;

        const to = fitted(...from);
        const canvas = new OffscreenCanvas(...to);
        const context = canvas.getContext('2d');
        if (!context) return untouched;
        context.imageSmoothingEnabled = true;
        context.imageSmoothingQuality = 'high';
        context.drawImage(bitmap, 0, 0, ...to);

        const type = file.type !== 'image/jpeg' && hasTransparency(context, ...to) ? file.type : 'image/jpeg';
        const blob = await canvas.convertToBlob(type === 'image/png' ? { type } : { type, quality: JPEG_QUALITY });
        if (blob.size > MAX_BYTES) return 'too-large';

        return {
            file: new File([blob], file.name, { type: blob.type, lastModified: file.lastModified }),
            resized: { from, to },
        };
    } catch {
        return untouched;
    } finally {
        bitmap.close();
    }
}

/** What the page says about a photo that was made smaller. */
export function resizedNotice({ from, to }: { from: Size; to: Size }) {
    return `The photo was made smaller, from ${from[0]} × ${from[1]} to ${to[0]} × ${to[1]} pixels.`;
}
