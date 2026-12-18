import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { resolve } from 'node:path';
import { readFileSync } from 'node:fs';

const { version } = JSON.parse(readFileSync(resolve(import.meta.dirname, 'package.json'), 'utf8'));

// Two separate bundles: the app window (Svelte) and the reminder card (vanilla TS),
// so the card that appears every 20 minutes loads as little code as possible.
export default defineConfig(({ mode }) => ({
  plugins: [svelte()],
  // Shown next to "Check for updates"; package.json is the one place the version lives.
  define: { __APP_VERSION__: JSON.stringify(version) },
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: {
    target: 'es2022',
    cssCodeSplit: true,
    modulePreload: { polyfill: false }, // WebView2 supports modulepreload natively
    reportCompressedSize: true,
    rollupOptions: {
      input: {
        app: resolve(import.meta.dirname, 'src/windows/app/index.html'),
        reminder: resolve(import.meta.dirname, 'src/windows/reminder/index.html'),
        // The browser preview also gets the landing page that links to both windows.
        ...(mode === 'demo' ? { index: resolve(import.meta.dirname, 'index.html') } : {}),
      },
    },
  },
  test: { environment: 'node', include: ['src/**/*.test.ts'] },
}));
