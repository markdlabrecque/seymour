/** The image types browsers show, which the library keeps as they are. */
const WEB_TYPES = ['image/jpeg', 'image/png', 'image/gif', 'image/webp', 'image/bmp'];
/** What the library turns into a JPEG. */
const HEIF_TYPES = ['image/heic', 'image/heif'];
/** A browser that doesn't know HEIF gives such a file no type, so it goes by its name. */
const HEIF_EXTENSIONS = ['.heic', '.heif'];

/** Whether a pasted or dropped file is one the library takes. The server decides by its contents. */
export function isAcceptedImage(file: { name: string; type: string }): boolean {
    if (WEB_TYPES.includes(file.type) || HEIF_TYPES.includes(file.type)) return true;
    const name = file.name.toLowerCase();
    return file.type === '' && HEIF_EXTENSIONS.some((extension) => name.endsWith(extension));
}

/** The parts of `navigator` that tell an iPhone or iPad from other devices. */
export interface Device {
    userAgent: string;
    maxTouchPoints: number;
}

/**
 * The upload field's `accept`. An iPhone or iPad converts a HEIC photograph to JPEG itself, but only
 * while the list leaves HEIC out, so there it does. Elsewhere the list names the extensions, or the
 * file picker hides `.heic` files.
 */
export function uploadAccept(device: Device | undefined = globalThis.navigator): string {
    // An iPad says it is a Mac, and no Mac has a touch screen.
    const apple =
        device !== undefined &&
        (/iPhone|iPad|iPod/.test(device.userAgent) ||
            (device.userAgent.includes('Macintosh') && device.maxTouchPoints > 1));
    return [...WEB_TYPES, ...(apple ? [] : HEIF_EXTENSIONS)].join(',');
}
