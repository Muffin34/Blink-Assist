import { specsSvg, DEFAULT_OUTFIT } from '../../src/lib/specs.ts';
const o = (x: object) => ({ ...DEFAULT_OUTFIT, ...x });
const out: Record<string, string> = {
  tired: specsSvg({ mood: 'skip', size: 560 }),
  away: specsSvg({ mood: 'away', size: 560 }),
  done: specsSvg({ mood: 'done', size: 560 }),
  hello: specsSvg({ mood: 'hello', size: 440 }),
  fit0: specsSvg({ mood: 'proud', size: 560 }),
  fit1: specsSvg({ mood: 'proud', size: 560, outfit: o({ frame: 'coral', beanie: true }) }),
  fit2: specsSvg({ mood: 'proud', size: 560, outfit: o({ frame: 'mint', beanie: true, scarf: true }) }),
  fit3: specsSvg({ mood: 'proud', size: 560, outfit: o({ frame: 'mint', scarf: true, plant: true }), plantStage: 3 }),
  fit4: specsSvg({ mood: 'proud', size: 560, outfit: o({ frame: 'gold', shades: true }) }),
};
process.stdout.write(JSON.stringify(out));
