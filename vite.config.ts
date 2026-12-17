import inertia from '@inertiajs/vite';
import { readFileSync } from 'node:fs';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import { defineConfig, lazyPlugins, type Plugin } from 'vite-plus';

// The fonts' licence (OFL) asks for its text to travel with every copy of them.
const fontLicences: Plugin = {
    name: 'font-licences',
    apply: 'build',
    generateBundle() {
        for (const font of ['instrument-sans', 'instrument-serif']) {
            this.emitFile({
                type: 'asset',
                fileName: `licences/${font}.txt`,
                source: readFileSync(new URL(`./node_modules/@fontsource/${font}/LICENSE`, import.meta.url), 'utf8'),
            });
        }
    },
};

export default defineConfig({
    lint: {
        ignorePatterns: ['public/**', 'bootstrap/ssr/**', 'storage/**', 'target/**'],
        options: { denyWarnings: true, typeAware: true, typeCheck: true },
        // Setting `plugins` replaces Oxlint's defaults, so the default set is listed too.
        plugins: ['eslint', 'typescript', 'unicorn', 'oxc', 'react', 'jsx-a11y'],
        rules: {
            'react/rules-of-hooks': 'error',
            'react/exhaustive-deps': 'error',
            'typescript/no-explicit-any': 'error',
        },
    },
    fmt: {
        printWidth: 120,
        tabWidth: 4,
        singleQuote: true,
        // TOML belongs to the Rust side (Cargo.toml, deny.toml, rust-toolchain.toml); keep its hand layout.
        // schema.ts is generated from Rust (src/content/schema.rs), which checks it stays current.
        ignorePatterns: ['**/*.md', '**/*.toml', 'resources/views/**', 'resources/js/components/fields/schema.ts'],
    },
    // Tests call plain functions, and the Laravel plugin refuses to start a dev server in CI.
    plugins: lazyPlugins(() =>
        process.env['VITEST']
            ? []
            : [
                  laravel({
                      input: 'resources/js/app.tsx',
                      refresh: ['resources/views/**'],
                      // The Rust server uses HTTP by default.
                      detectTls: false,
                  }),
                  inertia(),
                  react(),
                  tailwindcss(),
                  fontLicences,
              ],
    ),
    // The Laravel plugin, which tests run without, is what otherwise defines this.
    resolve: { alias: { '@': '/resources/js' } },
    server: {
        host: 'localhost',
        // The app writes to storage/ and Cargo to target/: neither is a change to the frontend.
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
});
