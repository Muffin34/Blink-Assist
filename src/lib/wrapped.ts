/**
 * The weekly Wrapped card, drawn on a canvas so the picture shown is the picture copied or
 * saved. Everything is drawn here, on this PC; nothing is uploaded.
 */
import type { Wrapped } from './api/types';
import { specsSvg, type Outfit } from './specs';
import type { Voice } from './voice';

export const WRAPPED_W = 1080;
export const WRAPPED_H = 1350;

const NAVY = '#1d3447';
const PANEL = '#264561';
const CREAM = '#fbf7ef';
const SKY = '#8db7d6';
const SUN = '#e9a65a';
const SOFT = '#b9cddc';

/** "Dec 14 \u2013 20" or "Nov 30 \u2013 Dec 6" for the week that began `startsDaysAgo` days ago. */
export function weekLabel(startsDaysAgo: number, today: Date = new Date()): string {
  const start = new Date(today.getFullYear(), today.getMonth(), today.getDate() - startsDaysAgo);
  const end = new Date(start.getFullYear(), start.getMonth(), start.getDate() + 6);
  const month = (d: Date) => d.toLocaleDateString('en-US', { month: 'short' });
  const tail = start.getMonth() === end.getMonth() ? `${end.getDate()}` : `${month(end)} ${end.getDate()}`;
  return `${month(start)} ${start.getDate()} \u2013 ${tail}`;
}

export function minutesText(m: number): string {
  if (m < 60) return `${m} min`;
  const h = Math.floor(m / 60);
  const r = m % 60;
  return r ? `${h} h ${r} min` : `${h} h`;
}

export interface WrappedStat {
  value: string;
  label: string;
}

const WEEKDAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];

/** The numbers on the card, in order. */
export function wrappedStats(w: Wrapped): WrappedStat[] {
  const good = `${w.goodDays} good ${w.goodDays === 1 ? 'day' : 'days'}`;
  return [
    { value: minutesText(w.restMinutes), label: 'spent looking away' },
    { value: `${w.taken} of ${w.due}`, label: `breaks taken, ${good}` },
    {
      value: w.bestDay == null ? '\u2013' : (WEEKDAYS[w.bestDay] ?? '\u2013'),
      label: w.bestDay == null ? 'best day' : `best day, ${w.bestDayTaken} ${w.bestDayTaken === 1 ? 'break' : 'breaks'} taken`,
    },
    { value: w.longestStretchMinutes > 0 ? minutesText(w.longestStretchMinutes) : '\u2013', label: 'longest stretch without a break' },
    { value: `${w.bestStreak} ${w.bestStreak === 1 ? 'day' : 'days'}`, label: 'longest streak' },
  ];
}

/** Specs' line at the bottom of the card. */
export function wrappedLine(voice: Voice, w: Wrapped): string {
  const share = w.due > 0 ? w.taken / w.due : 0;
  if (w.bestWeekEver && share >= 0.5) {
    return { calm: 'Your best week yet. Well done.', bestie: 'Best week EVER. Main character energy.', unhinged: 'Best week ever. Frame it. Tattoo it.' }[voice];
  }
  if (w.due === 0) {
    return { calm: 'A quiet week. See you next week.', bestie: 'Quiet week? Same time next week, bestie.', unhinged: 'Zero breaks due. Were you even here?' }[voice];
  }
  if (share >= 0.75) {
    return { calm: 'Your eyes had a good week.', bestie: 'Your eyes said thank you. Iconic week.', unhinged: 'Eyes: moisturised. Week: conquered.' }[voice];
  }
  return { calm: 'Next week, a few more breaks.', bestie: 'Next week we lock in. I believe in you.', unhinged: 'The screen won this week. Rematch Monday.' }[voice];
}

function roundRect(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, r);
  ctx.fill();
}

function loadImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error('image'));
    img.src = src;
  });
}

export interface WrappedLook {
  outfit: Outfit;
  voice: Voice;
  today?: Date;
}

/** Draws the card. Resolves once Specs and the fonts are in. */
export async function drawWrapped(canvas: HTMLCanvasElement, w: Wrapped, look: WrappedLook): Promise<void> {
  canvas.width = WRAPPED_W;
  canvas.height = WRAPPED_H;
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const font = (weight: number, px: number) => `${weight} ${px}px Geist, 'Segoe UI', system-ui, sans-serif`;
  try {
    await Promise.all([document.fonts.load(font(600, 40)), document.fonts.load(font(400, 40))]);
  } catch {
    // The system font stands in.
  }

  ctx.fillStyle = NAVY;
  ctx.fillRect(0, 0, WRAPPED_W, WRAPPED_H);
  // Soft round shapes in the corners, like the card's hills.
  ctx.fillStyle = PANEL;
  ctx.beginPath();
  ctx.arc(WRAPPED_W - 80, 140, 260, 0, Math.PI * 2);
  ctx.fill();
  ctx.fillStyle = SUN;
  ctx.beginPath();
  ctx.arc(WRAPPED_W - 170, 190, 54, 0, Math.PI * 2);
  ctx.fill();

  ctx.textBaseline = 'alphabetic';
  ctx.fillStyle = SOFT;
  ctx.font = font(500, 34);
  ctx.fillText('Blink Assist', 80, 120);
  ctx.fillStyle = CREAM;
  ctx.font = font(600, 92);
  ctx.fillText('Your week,', 80, 238);
  ctx.fillText('wrapped', 80, 336);
  ctx.fillStyle = SOFT;
  ctx.font = font(400, 38);
  ctx.fillText(weekLabel(w.startsDaysAgo, look.today), 80, 400);

  // Specs, cheering in his outfit.
  try {
    const svg = specsSvg({ mood: 'done', outfit: look.outfit, size: 400, plantStage: 3 });
    const img = await loadImage(`data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`);
    ctx.drawImage(img, WRAPPED_W - 470, 470, 400, 400);
  } catch {
    // The numbers still make the card.
  }

  const stats = wrappedStats(w);
  let y = 500;
  for (const [i, s] of stats.entries()) {
    ctx.fillStyle = i === 0 ? SUN : CREAM;
    ctx.font = font(600, i === 0 ? 96 : 64);
    ctx.fillText(s.value, 80, y + (i === 0 ? 60 : 40));
    ctx.fillStyle = SOFT;
    ctx.font = font(400, 32);
    ctx.fillText(s.label, 80, y + (i === 0 ? 108 : 84));
    y += i === 0 ? 156 : 124;
  }

  ctx.fillStyle = PANEL;
  roundRect(ctx, 60, WRAPPED_H - 190, WRAPPED_W - 120, 120, 60);
  ctx.fillStyle = CREAM;
  ctx.font = font(500, 38);
  ctx.textAlign = 'center';
  ctx.fillText(wrappedLine(look.voice, w), WRAPPED_W / 2, WRAPPED_H - 117);
  ctx.textAlign = 'start';
  ctx.fillStyle = SKY;
  ctx.font = font(400, 26);
  ctx.fillText('Blink Assist: github.com/muffin34/blink-assist', 80, WRAPPED_H - 30);
}

/** The canvas as PNG bytes. */
export function canvasPng(canvas: HTMLCanvasElement): Promise<Blob> {
  return new Promise((resolve, reject) =>
    canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('png'))), 'image/png'),
  );
}
