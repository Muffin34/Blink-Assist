import { expect, it } from 'vitest';
import { formatDuration } from './format';

it('formats minutes the way the design shows them', () => {
  expect(formatDuration(0)).toBe('0 min');
  expect(formatDuration(40)).toBe('40 min');
  expect(formatDuration(60)).toBe('1 h');
  expect(formatDuration(370)).toBe('6 h 10 min');
});
