import { describe, expect, it } from 'vitest';
import { DEFAULT_OUTFIT, isNightcapHour, plantStage, specsSvg, type Mood } from './specs';

const MOODS: Mood[] = ['hello', 'away', 'peek', 'done', 'skip', 'snooze', 'proud'];

describe('Specs', () => {
  it('draws every mood as one svg with no inline styles', () => {
    for (const mood of MOODS) {
      const svg = specsSvg({ mood });
      // The namespace lets it load as an image too (the Wrapped card).
      expect(svg.startsWith('<svg xmlns="http://www.w3.org/2000/svg" class="specs specs--' + mood)).toBe(true);
      expect(svg.endsWith('</svg>')).toBe(true);
      expect(svg).not.toMatch(/style=/);
      expect(svg).not.toMatch(/NaN|undefined/);
    }
  });

  it('is hidden from screen readers unless it is given a name', () => {
    expect(specsSvg({ mood: 'hello' })).toContain('aria-hidden="true"');
    const named = specsSvg({ mood: 'hello', label: 'Specs <waves>' });
    expect(named).toContain('role="img" aria-label="Specs waves"');
  });

  it('wears only what the outfit says', () => {
    const plain = specsSvg({ mood: 'away' });
    expect(plain).not.toContain('#e0645a'); // no scarf, no coral frames
    expect(plain).not.toContain('sp-plant');
    const dressed = specsSvg({
      mood: 'away',
      outfit: { ...DEFAULT_OUTFIT, frame: 'gold', scarf: true, beanie: true, shades: true, plant: true },
      plantStage: 3,
    });
    expect(dressed).toContain('#d4a017');
    expect(dressed).toContain('sp-plant');
    expect(dressed).toContain('#e08f1c'); // beanie band
    expect(dressed).toContain('opacity="0.88"'); // shades
  });

  it('puts on the nightcap instead of the beanie late at night', () => {
    const svg = specsSvg({ mood: 'snooze', outfit: { ...DEFAULT_OUTFIT, beanie: true, cap: 'plum' }, nightcap: true });
    expect(svg).toContain('#8a4f9e');
    expect(svg).not.toContain('#e08f1c');
  });

  it('knows when it is nightcap time and how big the plant is', () => {
    expect([21, 22, 3, 5, 6].map(isNightcapHour)).toEqual([false, true, true, true, false]);
    expect([0, 4, 5, 13, 14, 29, 30, 300].map(plantStage)).toEqual([0, 0, 1, 1, 2, 2, 3, 3]);
  });
});
