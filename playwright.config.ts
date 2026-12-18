import { defineConfig } from '@playwright/test';

// Web-mode tests: both windows run in a normal browser against the mock backend.
export default defineConfig({
  testDir: 'e2e',
  use: { baseURL: 'http://localhost:5173', trace: 'off' },
  webServer: { command: 'npm run dev:web', url: 'http://localhost:5173', reuseExistingServer: true },
});
