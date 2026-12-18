import { describe, expect, it } from 'vitest';
import { resolveTheme } from './theme';

const at = (hh: number, mm: number) => new Date(2026, 11, 18, hh, mm);

describe('resolveTheme', () => {
  it('follows Windows when set to system', () => {
    expect(resolveTheme('system', true, at(12, 0), '19:00', '07:00')).toBe('night');
    expect(resolveTheme('system', false, at(23, 0), '19:00', '07:00')).toBe('day');
  });

  it('keeps day and night fixed', () => {
    expect(resolveTheme('day', true, at(23, 0), '19:00', '07:00')).toBe('day');
    expect(resolveTheme('night', false, at(12, 0), '19:00', '07:00')).toBe('night');
  });

  it('handles night hours that cross midnight', () => {
    const r = (h: number, m: number) => resolveTheme('scheduled', false, at(h, m), '19:00', '07:00');
    expect(r(23, 30)).toBe('night');
    expect(r(6, 59)).toBe('night');
    expect(r(19, 0)).toBe('night');
    expect(r(7, 0)).toBe('day');
    expect(r(18, 59)).toBe('day');
  });

  it('handles night hours within one day', () => {
    const r = (h: number) => resolveTheme('scheduled', false, at(h, 0), '01:00', '05:00');
    expect(r(3)).toBe('night');
    expect(r(6)).toBe('day');
  });

  it('treats equal start and end as never night', () => {
    expect(resolveTheme('scheduled', false, at(22, 0), '22:00', '22:00')).toBe('day');
    expect(resolveTheme('scheduled', false, at(3, 0), '22:00', '22:00')).toBe('day');
  });

  it('falls back to day for malformed times', () => {
    expect(resolveTheme('scheduled', false, at(23, 0), '7pm', '07:00')).toBe('day');
  });
});
