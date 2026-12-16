// Fails if a public page loads the rich-text editor. Run after `npm run build`.
//
// Follows each public page's static imports through the Vite manifest and searches every chunk
// it reaches for TipTap or ProseMirror code. Dynamic imports are skipped: the app entry lazily
// imports every page, admin pages included, but only loads the one being shown.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const build = fileURLToPath(new URL('../public/build/', import.meta.url));
const manifest = JSON.parse(readFileSync(`${build}manifest.json`, 'utf8'));

const publicPages = [
    'resources/js/app.tsx',
    'resources/js/pages/Articles/Index.tsx',
    'resources/js/pages/Articles/Show.tsx',
    'resources/js/pages/Error.tsx',
    'resources/js/pages/Home.tsx',
    'resources/js/pages/Pages/Show.tsx',
];
const editorCode = /tiptap|prosemirror/i;

let failed = false;

for (const page of publicPages) {
    if (!manifest[page]) {
        console.error(`${page} is missing from the build manifest`);
        failed = true;
        continue;
    }

    const seen = new Set();
    const queue = [page];

    while (queue.length > 0) {
        const key = queue.pop();
        if (seen.has(key)) continue;
        seen.add(key);

        const chunk = manifest[key];
        if (chunk.file.endsWith('.js') && editorCode.test(readFileSync(`${build}${chunk.file}`, 'utf8'))) {
            console.error(`${page} loads editor code through ${chunk.file}`);
            failed = true;
        }
        queue.push(...(chunk.imports ?? []));
    }
}

if (failed) process.exit(1);
console.log(`No editor code in ${publicPages.length} public entry points.`);
