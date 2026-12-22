/**
 * Specs, the mascot, drawn as an SVG string so the reminder card, the app window and the
 * Wrapped image all share one drawing. Shapes follow the approved design: circles and rounded
 * shapes only, eyes low on the face, the mouth a little off-centre.
 *
 * The markup uses presentation attributes only (no `style=`), because the app's content
 * security policy blocks inline styles. Animation comes from classes styled in specs.css.
 */

export type Mood = 'hello' | 'away' | 'peek' | 'done' | 'skip' | 'snooze' | 'proud' | 'blink' | 'palm' | 'stretch' | 'caught' | 'cross' | 'sulk';

export type FrameColor = 'classic' | 'coral' | 'mint' | 'gold';
export type CapColor = 'navy' | 'plum' | 'sunset';

/** What Specs wears. Matches `Outfit` in src-tauri/src/settings.rs. */
export interface Outfit {
  frame: FrameColor;
  beanie: boolean;
  scarf: boolean;
  shades: boolean;
  plant: boolean;
  cap: CapColor;
}

export const DEFAULT_OUTFIT: Outfit = {
  frame: 'classic',
  beanie: false,
  scarf: false,
  shades: false,
  plant: false,
  cap: 'navy',
};

interface SpecsOptions {
  mood: Mood;
  outfit?: Outfit;
  /** The nightcap, worn late at night (about 10 pm to 6 am). */
  nightcap?: boolean;
  /** Pixel size of the square drawing. */
  size?: number;
  /** How grown the desk plant is, 0 to 3; only drawn when the outfit has the plant. */
  plantStage?: number;
  /** An accessible name; without one the drawing is hidden from screen readers. */
  label?: string;
  /** Something of the day: a mug of tea, a flower on his head, or a balloon. */
  prop?: Prop;
}

export type Prop = 'mug' | 'flower' | 'balloon';

const BODY = '#8db7d6';
const LINE = '#2f5b78';
const INK = '#17232b';
const BLUSH = '#f6a8b0';

const FRAME_COLORS: Record<FrameColor, string> = {
  classic: '#2f5b78',
  coral: '#e0645a',
  mint: '#2f9c7e',
  gold: '#d4a017',
};

const CAP_COLORS: Record<CapColor, string> = {
  navy: '#3d6d92',
  plum: '#8a4f9e',
  sunset: '#e8875a',
};

type Eye = 'open' | 'teary' | 'happy' | 'sleep';
type MouthKind = 'o' | 'open' | 'wobble' | 'w' | 'smile';

interface Pose {
  eye: Eye;
  dx: number;
  dy: number;
  mouth: MouthKind;
  armL: number;
  armR: number;
  party?: boolean;
  zzz?: boolean;
  /** Hands drawn over the glasses (palming), so they go on top of the lenses. */
  cover?: boolean;
  /** Eyebrows: stern (angled down to the middle) or sad (raised in the middle). */
  brows?: boolean | 'sad';
  /** Arms folded across the tummy, instead of at the sides. */
  fold?: boolean;
}

const POSES: Record<Mood, Pose> = {
  hello: { eye: 'open', dx: 1, dy: 0, mouth: 'smile', armL: 15, armR: -150 },
  away: { eye: 'open', dx: 4, dy: -2, mouth: 'o', armL: 20, armR: -115 },
  peek: { eye: 'open', dx: -3, dy: 1, mouth: 'o', armL: 10, armR: -10 },
  done: { eye: 'happy', dx: 0, dy: 0, mouth: 'open', armL: 140, armR: -140, party: true },
  skip: { eye: 'teary', dx: -2, dy: 1, mouth: 'wobble', armL: -18, armR: 18 },
  snooze: { eye: 'sleep', dx: 0, dy: 0, mouth: 'w', armL: 12, armR: -12, zzz: true },
  proud: { eye: 'happy', dx: 0, dy: 0, mouth: 'smile', armL: 30, armR: -30 },
  // Looks straight at you, blinking slowly (the blink-along).
  blink: { eye: 'open', dx: 0, dy: 0, mouth: 'smile', armL: 18, armR: -18 },
  // Eyes shut, warm hands cupped over the glasses.
  palm: { eye: 'sleep', dx: 0, dy: 0, mouth: 'smile', armL: 0, armR: 0, cover: true },
  // Caught you: looking right at you, wagging a finger (strict breaks).
  caught: { eye: 'open', dx: 0, dy: 1, mouth: 'o', armL: 12, armR: -172, brows: true },
  // Caught twice: arms folded, not impressed.
  cross: { eye: 'open', dx: 0, dy: 1, mouth: 'wobble', armL: 0, armR: 0, brows: true, fold: true },
  // Three times or more: he gives up and sulks.
  sulk: { eye: 'teary', dx: -2, dy: 3, mouth: 'wobble', armL: 4, armR: -4, brows: 'sad' },
  // Both arms up: the stand-up break.
  stretch: { eye: 'happy', dx: 0, dy: 0, mouth: 'open', armL: 165, armR: -165 },
};

const LENS_L = 44;
const LENS_R = 76;
const LENS_Y = 66;
const MOUTH_X = 62;
const MOUTH_Y = 87;

function mouth(kind: MouthKind, x: number, y: number): { d: string; fill: string } {
  switch (kind) {
    case 'o':
      return { d: `M${x - 2.6} ${y} a2.6 3.2 0 1 0 5.2 0 a2.6 3.2 0 1 0 -5.2 0`, fill: INK };
    case 'open':
      return { d: `M${x - 8} ${y - 2} Q${x} ${y + 11} ${x + 8} ${y - 2} Z`, fill: '#c2464f' };
    case 'wobble':
      return { d: `M${x - 6} ${y + 1} q1.5 -2.5 3 0 q1.5 2.5 3 0 q1.5 -2.5 3 0 q1.5 2.5 3 0`, fill: 'none' };
    case 'smile':
      return { d: `M${x - 6} ${y - 1} Q${x} ${y + 6} ${x + 6} ${y - 1}`, fill: 'none' };
    case 'w':
      return {
        d: `M${x - 6} ${y} Q${x - 3} ${y + 4} ${x} ${y} Q${x + 3} ${y + 4} ${x + 6} ${y}`,
        fill: 'none',
      };
  }
}

function arc(kind: Eye, x: number, y: number, w: number): string {
  if (kind === 'happy') return `M${x - w} ${y + 2} Q${x} ${y - w} ${x + w} ${y + 2}`;
  return `M${x - w} ${y - 1} Q${x} ${y + w * 0.8} ${x + w} ${y - 1}`;
}

function eyes(p: Pose): string {
  if (p.eye === 'happy' || p.eye === 'sleep') {
    const d = `${arc(p.eye, LENS_L, LENS_Y, 6)} ${arc(p.eye, LENS_R, LENS_Y, 6)}`;
    return `<path d="${d}" stroke="${INK}" stroke-width="3" fill="none" stroke-linecap="round"/>`;
  }
  const big = p.eye === 'teary';
  const rx = big ? 6.2 : 5.4;
  const ry = big ? 7.4 : 6.6;
  const y = LENS_Y + p.dy;
  const one = (cx: number) =>
    `<ellipse cx="${cx}" cy="${y}" rx="${rx}" ry="${ry}" fill="${INK}"/>` +
    `<circle cx="${cx + 2}" cy="${y - 2.6}" r="2.3" fill="#fff"/>` +
    `<circle cx="${cx - 1.8}" cy="${y + 2.6}" r="1.1" fill="#fff"/>`;
  const tear = big ? `<path d="M${LENS_L - 4} ${LENS_Y + 9} q-3.5 6 0 8 q3.5 -2 0 -8z" fill="#8fd0f5"/>` : '';
  return (
    `<g class="sp-look"><g class="sp-glance"><g class="sp-blink">${one(LENS_L + p.dx)}${one(LENS_R + p.dx)}</g></g></g>` + tear
  );
}

function arm(cls: string, angle: number, x: number): string {
  return (
    `<g class="${cls}"><g transform="rotate(${angle} ${x} 70)">` +
    `<ellipse cx="${x}" cy="81" rx="6.5" ry="11" fill="${BODY}" stroke="${LINE}" stroke-width="2.5"/></g></g>`
  );
}

function plant(stage: number): string {
  const s = Math.max(0, Math.min(3, Math.round(stage)));
  const leaves = [
    '<ellipse cx="108" cy="92" rx="2.6" ry="5" fill="#4caf7a"/>',
    '<ellipse cx="103.5" cy="90" rx="2.4" ry="4.6" transform="rotate(-35 103.5 90)" fill="#5cbf8a"/>',
    '<ellipse cx="112.5" cy="89" rx="2.4" ry="4.6" transform="rotate(35 112.5 89)" fill="#5cbf8a"/>',
    '<circle cx="108" cy="84" r="2.8" fill="#f6a8b0"/>',
  ];
  return (
    `<g class="sp-plant">${leaves.slice(0, s + 1).join('')}` +
    `<rect x="101" y="96" width="14" height="11" rx="3.5" fill="#d98b5f"/>` +
    `<rect x="99.5" y="94" width="17" height="4.5" rx="2.2" fill="#c47a50"/></g>`
  );
}

function prop(kind: Prop): string {
  switch (kind) {
    case 'mug':
      // A mug of tea by his left foot, steaming.
      return (
        '<g class="sp-prop"><path d="M8 90 h13 v9 a4 4 0 0 1 -4 4 h-5 a4 4 0 0 1 -4 -4z" fill="#f7f3ea" stroke="#2f5b78" stroke-width="2"/>' +
        '<path d="M21 92 a3.4 3.4 0 0 1 0 6.8" fill="none" stroke="#2f5b78" stroke-width="2"/>' +
        '<path class="sp-steam" d="M12 86 q-2 -3 0 -6 M17 86 q2 -3 0 -6" fill="none" stroke="#9fb4c3" stroke-width="1.6" stroke-linecap="round"/></g>'
      );
    case 'flower':
      // A daisy tucked into his tuft.
      return (
        '<g class="sp-prop"><circle cx="46" cy="28" r="3.2" fill="#fff" stroke="#e8c7cf" stroke-width="1"/>' +
        '<circle cx="40" cy="26" r="3.2" fill="#fff" stroke="#e8c7cf" stroke-width="1"/>' +
        '<circle cx="42" cy="32" r="3.2" fill="#fff" stroke="#e8c7cf" stroke-width="1"/>' +
        '<circle cx="45" cy="22.6" r="3.2" fill="#fff" stroke="#e8c7cf" stroke-width="1"/>' +
        '<circle cx="39" cy="21" r="3.2" fill="#fff" stroke="#e8c7cf" stroke-width="1"/>' +
        '<circle cx="42.4" cy="26.4" r="3" fill="#f5c542"/></g>'
      );
    case 'balloon':
      // A balloon on a string, tied to his right side.
      return (
        '<g class="sp-prop sp-balloon"><path d="M96 74 q8 -14 6 -34" fill="none" stroke="#2f5b78" stroke-width="1.2"/>' +
        '<ellipse cx="103" cy="26" rx="9" ry="11" fill="#e0645a"/>' +
        '<path d="M100 37 l3 3 l3 -3z" fill="#e0645a"/><ellipse cx="99.5" cy="21" rx="2.2" ry="3.4" fill="#fff" opacity="0.55"/></g>'
      );
  }
}

/** Specs as SVG markup. */
export function specsSvg(opts: SpecsOptions): string {
  const p = POSES[opts.mood];
  const o = opts.outfit ?? DEFAULT_OUTFIT;
  const size = opts.size ?? 64;
  const frame = FRAME_COLORS[o.frame] ?? FRAME_COLORS.classic;
  const m = mouth(p.mouth, MOUTH_X, MOUTH_Y);
  const a11y = opts.label
    ? `role="img" aria-label="${opts.label.replace(/[<>&"]/g, '')}"`
    : 'aria-hidden="true"';

  const parts: string[] = [];
  parts.push(`<svg xmlns="http://www.w3.org/2000/svg" class="specs specs--${opts.mood}" ${a11y} width="${size}" height="${size}" viewBox="0 0 120 120">`);
  if (o.plant) parts.push(plant(opts.plantStage ?? 0));
  parts.push('<g class="sp-bob"><g class="sp-jump">');
  // Feet, tuft, body.
  parts.push(
    `<ellipse cx="46" cy="100" rx="9" ry="4.5" fill="${LINE}"/>`,
    `<ellipse cx="74" cy="100" rx="9" ry="4.5" fill="${LINE}"/>`,
    `<circle cx="54" cy="26" r="6" fill="${BODY}" stroke="${LINE}" stroke-width="2.5"/>`,
    `<circle cx="64" cy="23" r="7" fill="${BODY}" stroke="${LINE}" stroke-width="2.5"/>`,
    `<circle cx="60" cy="62" r="38" fill="${BODY}" stroke="${LINE}" stroke-width="3"/>`,
  );
  if (o.scarf) {
    parts.push(
      `<path d="M30 88 Q60 104 90 88 L92 95 Q60 112 28 95 Z" fill="#e0645a" stroke="#b84a42" stroke-width="2" stroke-linejoin="round"/>`,
      `<rect x="74" y="96" width="9" height="16" rx="4" transform="rotate(-12 78 96)" fill="#e0645a" stroke="#b84a42" stroke-width="2"/>`,
    );
  }
  // Arms after the body so they read as arms, not ears.
  if (p.fold) {
    // Folded arms: two stubby arms crossed over the tummy.
    parts.push(
      `<rect x="38" y="92" width="34" height="9" rx="4.5" transform="rotate(-9 55 96)" fill="${BODY}" stroke="${LINE}" stroke-width="2.5"/>`,
      `<rect x="48" y="92" width="34" height="9" rx="4.5" transform="rotate(9 65 96)" fill="${BODY}" stroke="${LINE}" stroke-width="2.5"/>`,
    );
  } else if (!p.cover) parts.push(arm('sp-arm-l', p.armL, 28), arm('sp-arm-r', p.armR, 92));
  parts.push(
    `<ellipse cx="32" cy="80" rx="6" ry="3.5" fill="${BLUSH}"/>`,
    `<ellipse cx="88" cy="80" rx="6" ry="3.5" fill="${BLUSH}"/>`,
  );
  // Glasses, then the eyes inside them.
  parts.push(
    `<circle cx="${LENS_L}" cy="${LENS_Y}" r="13" fill="#fff" stroke="${frame}" stroke-width="3"/>`,
    `<circle cx="${LENS_R}" cy="${LENS_Y}" r="13" fill="#fff" stroke="${frame}" stroke-width="3"/>`,
    `<path d="M57 65 Q60 62 63 65" stroke="${frame}" stroke-width="3" fill="none"/>`,
  );
  parts.push(eyes(p));
  if (o.shades) {
    parts.push(
      `<circle cx="${LENS_L}" cy="${LENS_Y}" r="11.5" fill="${INK}" opacity="0.88"/>`,
      `<circle cx="${LENS_R}" cy="${LENS_Y}" r="11.5" fill="${INK}" opacity="0.88"/>`,
      `<ellipse cx="${LENS_L - 4}" cy="${LENS_Y - 5}" rx="3.2" ry="1.6" fill="#fff" opacity="0.7"/>`,
      `<ellipse cx="${LENS_R - 4}" cy="${LENS_Y - 5}" rx="3.2" ry="1.6" fill="#fff" opacity="0.7"/>`,
    );
  }
  if (p.brows) {
    // Stern: high at the outside, low in the middle. Sad: the other way round.
    const [o, i] = p.brows === 'sad' ? [LENS_Y - 16, LENS_Y - 21] : [LENS_Y - 20, LENS_Y - 16];
    const d = `M${LENS_L - 11} ${o} L${LENS_L + 5} ${i} M${LENS_R + 11} ${o} L${LENS_R - 5} ${i}`;
    parts.push(`<path d="${d}" stroke="${INK}" stroke-width="3.2" stroke-linecap="round" fill="none"/>`);
  }
  if (p.cover) {
    // Cupped hands over both lenses, reaching up from the sides.
    const hand = (cx: number, tilt: number) =>
      `<ellipse cx="${cx}" cy="${LENS_Y + 3}" rx="12.5" ry="10.5" transform="rotate(${tilt} ${cx} ${LENS_Y + 3})" fill="${BODY}" stroke="${LINE}" stroke-width="2.5"/>`;
    parts.push(`<g class="sp-hands">${hand(LENS_L - 1, -18)}${hand(LENS_R + 1, 18)}</g>`);
  }
  if (o.frame === 'gold') {
    parts.push(`<circle cx="${LENS_R + 8}" cy="${LENS_Y - 9}" r="1.6" fill="#fff6c8"/>`);
  }
  parts.push(
    `<path class="sp-mouth" d="${m.d}" stroke="${INK}" stroke-width="2.6" fill="${m.fill}" stroke-linecap="round" stroke-linejoin="round"/>`,
  );
  // Headwear: the nightcap wins over the beanie at night.
  if (opts.nightcap) {
    const cap = CAP_COLORS[o.cap] ?? CAP_COLORS.navy;
    parts.push(
      `<path d="M28 40 Q50 6 96 18 Q93 30 92 36 Q60 24 28 40Z" fill="${cap}" stroke="#fff" stroke-opacity="0.55" stroke-width="1.6" stroke-linejoin="round"/>`,
      `<circle cx="97" cy="17" r="6" fill="#fff"/>`,
    );
  } else if (o.beanie) {
    parts.push(
      `<path d="M27 44 Q30 14 60 13 Q90 14 93 44 Z" fill="#f5a524"/>`,
      `<rect x="24" y="38" width="72" height="11" rx="5.5" fill="#e08f1c"/>`,
      `<circle cx="60" cy="11" r="6" fill="#fff3d6"/>`,
    );
  }
  if (opts.prop) parts.push(prop(opts.prop));
  parts.push('</g></g>');
  if (p.party) {
    parts.push(
      '<g class="sp-party">',
      '<circle cx="103" cy="14" r="5" fill="#f5a524"/>',
      '<circle cx="13.5" cy="30" r="3.5" fill="#e0645a"/>',
      '<circle cx="108.5" cy="34" r="2.5" fill="#2f9c7e"/>',
      '<circle cx="18" cy="12" r="2.5" fill="#8db7d6"/>',
      '<path d="M20 96 c-3 -4 -9 -1 -6 4 l6 6 l6 -6 c3 -5 -3 -8 -6 -4z" fill="#f6a8b0"/>',
      '</g>',
    );
  }
  if (p.zzz) {
    parts.push(
      '<g class="sp-zzz">',
      '<text x="100" y="46" font-size="15" font-weight="600" fill="#9b8cf0">z</text>',
      '<text x="109" y="36" font-size="10" font-weight="600" fill="#9b8cf0">z</text>',
      '</g>',
    );
  }
  parts.push('</svg>');
  return parts.join('');
}

/** Which plant stage goes with a streak: a sprout, then leaves, then a flower at 30 days. */
export function plantStage(streak: number): number {
  if (streak >= 30) return 3;
  if (streak >= 14) return 2;
  if (streak >= 5) return 1;
  return 0;
}

/** Late at night, Specs wears his nightcap (22:00 to 05:59). */
export function isNightcapHour(hour: number): boolean {
  return hour >= 22 || hour < 6;
}
