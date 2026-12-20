import { defineConfig } from 'vite';
import { resolve } from 'node:path';
import { readFileSync } from 'node:fs';

const { version } = JSON.parse(readFileSync(resolve(import.meta.dirname, 'package.json'), 'utf8'));

// The project page for GitHub Pages (site/). `npm run build:site` also puts the browser
// preview of the app under try/, which the page embeds and links to.
export default defineConfig({
  root: resolve(import.meta.dirname, 'site'),
  base: './',
  define: { __APP_VERSION__: JSON.stringify(version) },
  build: { outDir: resolve(import.meta.dirname, 'dist-site'), emptyOutDir: true, target: 'es2022' },
});
