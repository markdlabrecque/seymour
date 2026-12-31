import { Link, usePage } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import type { AdminNavLink } from '@/types/inertia';

interface Box {
    left: number;
    top: number;
    width: number;
    height: number;
}

// The layout mounts again at each visit, so the highlight starts where the last page left it and glides.
let lastBox: Box | null = null;

const link = 'relative z-10 rounded-full px-3.5 py-1.5 text-sm transition-colors duration-300';

/** Whether `href` is the section the editor is in: the address itself or one below it. */
function isCurrent(url: string, href: string) {
    const path = url.split('?')[0] ?? url;
    return path === href || path.startsWith(`${href}/`);
}

export default function PillNav({ links }: { links: AdminNavLink[] }) {
    const { url } = usePage();
    const list = useRef<HTMLUListElement>(null);
    const [box, setBox] = useState<Box | null>(lastBox);
    const current = links.find((entry) => isCurrent(url, entry.href));

    useEffect(() => {
        const element = list.current;
        if (!element) return;

        function measure() {
            const active = element?.querySelector<HTMLElement>('[aria-current="page"]');
            const next = active
                ? {
                      left: active.offsetLeft,
                      top: active.offsetTop,
                      width: active.offsetWidth,
                      height: active.offsetHeight,
                  }
                : null;
            lastBox = next;
            setBox(next);
        }

        measure();
        const observer = new ResizeObserver(measure);
        observer.observe(element);
        return () => observer.disconnect();
    }, [current?.href]);

    return (
        <ul ref={list} className="relative flex flex-wrap items-center gap-0.5">
            {box && (
                <li
                    aria-hidden="true"
                    className="absolute top-0 left-0 rounded-full bg-accent shadow-[0_4px_14px_-4px_var(--accent)] transition-[transform,width,height] duration-500 ease-spring"
                    style={{
                        width: box.width,
                        height: box.height,
                        transform: `translate(${box.left}px, ${box.top}px)`,
                    }}
                />
            )}
            {links.map((entry) => {
                const active = entry.href === current?.href;

                return (
                    <li key={entry.href}>
                        <Link
                            href={entry.href}
                            aria-current={active ? 'page' : undefined}
                            className={`${link} ${
                                active ? `text-accent-fg ${box ? '' : 'bg-accent'}` : 'text-muted hover:text-ink'
                            }`}
                        >
                            {entry.label}
                        </Link>
                    </li>
                );
            })}
        </ul>
    );
}
