import { useEffect, type RefObject } from 'react';

type Edge = 'top' | 'bottom';

export interface Insets {
    top: number;
    bottom: number;
}

/** Ctrl+S, or Cmd+S on a Mac. Ctrl+Shift+S and Ctrl+Alt+S are other commands. */
export function isSaveShortcut(event: {
    key: string;
    ctrlKey: boolean;
    metaKey: boolean;
    altKey: boolean;
    shiftKey: boolean;
}): boolean {
    return event.key.toLowerCase() === 's' && (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey;
}

/** Keeps `--sticky-top` or `--sticky-bottom` at the element's height, for scroll padding and caret scrolling. */
export function useStickyInset(ref: RefObject<HTMLElement | null>, edge: Edge) {
    useEffect(() => {
        const element = ref.current;
        if (!element) return;
        const name = `--sticky-${edge}`;
        const style = document.documentElement.style;
        const observer = new ResizeObserver(() => {
            style.setProperty(name, `${element.getBoundingClientRect().height}px`);
        });
        observer.observe(element);
        return () => {
            observer.disconnect();
            style.removeProperty(name);
        };
    }, [ref, edge]);
}

/** The heights the sticky bars take, 0 for one that is not there. */
export function stickyInsets(): Insets {
    const style = getComputedStyle(document.documentElement);
    const read = (edge: Edge) => Number.parseFloat(style.getPropertyValue(`--sticky-${edge}`)) || 0;
    return { top: read('top'), bottom: read('bottom') };
}

/** How far to scroll the window so `rect` sits clear of both bars, or 0 when it already does. */
export function scrollToClear(
    rect: { top: number; bottom: number },
    viewportHeight: number,
    insets: Insets,
    gap = 8,
): number {
    const top = insets.top + gap;
    const bottom = viewportHeight - insets.bottom - gap;
    if (rect.top < top) return rect.top - top;
    if (rect.bottom > bottom) return rect.bottom - bottom;
    return 0;
}
