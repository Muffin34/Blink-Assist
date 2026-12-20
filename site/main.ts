import { DEFAULT_OUTFIT, specsSvg, type FrameColor, type Mood, type Outfit } from '../src/lib/specs';
import '../src/lib/specs.css';

declare const __APP_VERSION__: string;

// Every Specs on the page is the app's own drawing (src/lib/specs.ts).
for (const el of document.querySelectorAll<HTMLElement>('[data-specs]')) {
  const words = (el.dataset.outfit ?? '').split(',').filter(Boolean);
  const frame = (['coral', 'mint', 'gold'] as FrameColor[]).find((f) => words.includes(f)) ?? 'classic';
  const outfit: Outfit = {
    ...DEFAULT_OUTFIT,
    frame,
    beanie: words.includes('beanie'),
    scarf: words.includes('scarf'),
    shades: words.includes('shades'),
    plant: words.includes('plant'),
  };
  el.innerHTML = specsSvg({
    mood: el.dataset.specs as Mood,
    outfit,
    size: Number(el.dataset.size ?? 64),
    plantStage: words.includes('stage3') ? 3 : 0,
  });
}

const version = document.getElementById('version');
if (version) version.textContent = `${__APP_VERSION__}`;

// The live card ends with a "Break taken" pill; start it again a little later, so visitors
// who scroll back see Specs wave once more.
const frame = document.querySelector<HTMLIFrameElement>('.card-frame');
if (frame) {
  setInterval(() => {
    const pill = frame.contentDocument?.getElementById('pill');
    if (pill && !pill.hidden) frame.contentWindow?.location.reload();
  }, 4000);
}
