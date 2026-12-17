// Fails if the built site would ask another host for a stylesheet or font, or ships the fonts
// without their licence. Run after `npm run build`.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const build = fileURLToPath(new URL('../public/build/', import.meta.url));
const remote = /(?:url\(\s*|@import\s*)["']?(?:https?:)?\/\/[^"')\s;]*/g;
const problems = [];

for (const file of readdirSync(`${build}assets`).filter((name) => name.endsWith('.css'))) {
    for (const [found] of readFileSync(`${build}assets/${file}`, 'utf8').matchAll(remote)) {
        problems.push(`assets/${file} loads from another host: ${found}`);
    }
}

for (const font of ['instrument-sans', 'instrument-serif']) {
    if (!existsSync(`${build}licences/${font}.txt`)) problems.push(`licences/${font}.txt is missing from the build`);
}

if (problems.length > 0) {
    console.error(problems.join('\n'));
    process.exit(1);
}
console.log('Built stylesheets load from this site only, and the font licences are there.');
