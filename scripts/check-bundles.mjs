// Checks the built pages against the bundle budgets in SPEC.md 7. Run after `npm run build`.
// Each page's size is every JS and CSS file it can load (static and lazy imports followed),
// gzipped. The font is left out, as the budget says.
import { readFileSync, appendFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { gzipSync } from 'node:zlib';

const DIST = 'dist';
const PAGES = {
  'Reminder card': { html: 'src/windows/reminder/index.html', budgetKb: 10 },
  'App window': { html: 'src/windows/app/index.html', budgetKb: 60 },
};

function files(html) {
  const htmlPath = join(DIST, html);
  const text = readFileSync(htmlPath, 'utf8');
  const start = [...text.matchAll(/(?:src|href)="([^"]+\.(?:js|css))"/g)].map((m) =>
    resolve(dirname(htmlPath), m[1].replace(/^\//, `${resolve(DIST)}/`)),
  );
  const seen = new Set();
  const queue = [...start];
  while (queue.length) {
    const f = queue.pop();
    if (seen.has(f)) continue;
    seen.add(f);
    if (!f.endsWith('.js')) continue;
    const js = readFileSync(f, 'utf8');
    for (const m of js.matchAll(/["'`](\.\.?\/[\w./-]+\.(?:js|css))["'`]/g)) queue.push(resolve(dirname(f), m[1]));
  }
  return [...seen];
}

let failed = false;
const lines = ['### Bundle sizes (SPEC.md 7)', '', '| Page | Files | Gzipped | Budget | |', '|---|---|---|---|---|'];
for (const [name, { html, budgetKb }] of Object.entries(PAGES)) {
  const list = files(html);
  if (list.some((f) => /mock/.test(f))) {
    console.error(`${name}: the production build can load the mock`);
    failed = true;
  }
  const kb = list.reduce((sum, f) => sum + gzipSync(readFileSync(f)).length, 0) / 1024;
  const ok = kb < budgetKb;
  failed ||= !ok;
  lines.push(`| ${name} | ${list.length} | ${kb.toFixed(1)} KB | < ${budgetKb} KB | ${ok ? 'pass' : '**over**'} |`);
}
const report = lines.join('\n');
console.log(report);
if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${report}\n\n`);
process.exit(failed ? 1 : 0);
