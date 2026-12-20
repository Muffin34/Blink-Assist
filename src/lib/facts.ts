/**
 * One short eye fact per break. Each is a plain, well-established claim (the kind eye-care
 * bodies such as the American Academy of Ophthalmology state), kept under 110 characters so
 * it fits in two lines on the card. They come in a fixed shuffled order and every one is
 * shown before any repeats (see `factAt`).
 */
export const FACTS: readonly string[] = [
  'People blink far less while staring at a screen, so eyes dry out faster.',
  'Many blinks at a screen are half-blinks. A full, slow blink spreads tears across the whole eye.',
  'Looking far away lets the focusing muscle inside your eye relax.',
  'To your eye, about 20 feet (6 metres) away is already "far": it barely has to focus.',
  'Your eye focuses by changing the shape of its lens.',
  'Tears have three layers: oil, water and mucus. The oil slows them drying out.',
  'One blink takes about a tenth to a third of a second.',
  'Time outdoors in daylight is linked to a lower chance of children becoming short-sighted.',
  'Short-sightedness is becoming more common worldwide, and it has risen fast in recent decades.',
  'Eye strain from screens is temporary: rest and breaks let it ease.',
  'Eye doctors suggest keeping your screen about an arm\u2019s length away.',
  'A screen a little below eye level means your eyelids cover more of your eye, so it dries less.',
  'A screen much brighter or darker than the room around it makes your eyes work harder.',
  'Fans, heaters and air conditioning blowing at your face dry your eyes faster.',
  'Reading in dim light doesn\u2019t damage your eyes. It just tires them sooner.',
  'Sitting close to a screen doesn\u2019t harm your eyes, but it can tire them.',
  'Eye doctors don\u2019t recommend blue-light glasses for eye strain: breaks help more.',
  'Your eyes jump about three times a second when you look around a scene.',
  'Each eye has a blind spot where the nerve leaves it. Your brain fills in the gap.',
  'The clear front of your eye, the cornea, has no blood vessels. It takes oxygen from the air.',
  'Your pupils widen in dim light and narrow in bright light, all on their own.',
  'Eyes take around 20 to 30 minutes to fully adjust to the dark.',
  'An eye exam can show early signs of diabetes and high blood pressure.',
  '20/20 vision means you see at 20 feet what a typical eye sees at 20 feet.',
  'A warm compress on closed eyes helps the oil glands in your eyelids.',
  'Bigger text means less squinting. Zooming in is fine.',
  'Eye strain often shows up as headaches, sore necks or blurry vision late in the day.',
  'Contact lens wearers often feel screen dryness more. Blinking fully helps.',
  'Your eyes turn inward to look at something close, and relax outward to look far.',
  'Glare on a screen makes you squint. Tilting it or closing a blind can stop it.',
] as const;

/** A fixed shuffle of the facts' indexes, so the order feels random but never repeats early. */
export const FACT_ORDER: readonly number[] = shuffled(FACTS.length, 20_20_20);

function shuffled(n: number, seed: number): number[] {
  const out = Array.from({ length: n }, (_, i) => i);
  let s = seed >>> 0;
  for (let i = n - 1; i > 0; i--) {
    // A small linear congruential generator: the same order on every PC.
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    const j = s % (i + 1);
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
}

/** The fact for the `n`th card (counting from 0). Every fact shows once before any repeats. */
export function factAt(n: number): string {
  const i = ((Math.floor(n) % FACTS.length) + FACTS.length) % FACTS.length;
  return FACTS[FACT_ORDER[i]];
}
