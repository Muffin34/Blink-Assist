# Blink Assist

A small Windows tray app that follows the 20-20-20 rule. After 20 minutes of real screen time, a quiet card in the top-right corner asks you to look at something 20 feet away for 20 seconds and blink. It stays silent when you're away or in a fullscreen game, video or presentation. Nothing leaves your PC.

The plan is in [SPEC.md](SPEC.md). The approved design is a private storyboard canvas linked from there.

## Meet Specs

Version 0.3.0 adds Specs, a small round friend in glasses who lives on the reminder card, in the tray and in the app. Specs waves, looks away with you and cheers when you finish. They change with the time of day, wear a nightcap late at night and catch snow in December. Pick how the card talks to you (Calm, Bestie or Unhinged), turn on a breathing guide, and press Ctrl+Alt+Shift+B (or your own shortcut) to take a break any time. Keep a streak with one free miss a week, earn 14 badges, unlock frames, hats and a plant for Specs, and share a weekly Wrapped picture. All of it is worked out on your PC.

## New in 0.4.0

Breaks got more to do. Every other card is a small eye exercise with Specs: blink along with him, look near then far, trace a figure 8, or cup your hands over your eyes (palming). Each card can show a tiny eye fact. An optional stand-up break every two hours gets you moving. Watching a video with no mouse or keyboard still counts as screen time, while music alone doesn't, and a locked PC counts as away. After a long fullscreen movie, the card says how long it was. Best day, best week and longest streak are kept as personal records, with a cheer when you beat one. The weekly recap arrives on Sunday evening with your best day and longest stretch, and Specs now has a room that fills with decor as your breaks add up.

## New in 0.5.3

A volume slider for Blink Assist's own sounds, in Settings. Sounds now start at 35%, about 18 dB quieter than before, so a PC turned all the way up gets no fright.

## New in 0.5.2

The breathing is now easy to see: the window's light swells and fades clearly every eight seconds, a soft light breathes behind Specs on Today, and the pane under the current page glows with it. With Windows' animation effects off, the window keeps breathing as a slow fade.

## New in 0.5.1

The app window breathes: a soft light behind everything swells and fades in the card's eight-second rhythm, and small things (the "now" line, today's bar and square) breathe with it. Buttons, fields and tiles are frosted glass that glows softly under the pointer, a glass pane slides under the current page, and pages settle in out of a soft blur.

## New in 0.5.0

Specs comes alive. On the break card his eyes follow your mouse, he gets crosser each time a strict break starts over, and he says hello after time away. He brings a mug, a flower or a balloon each day, and a taken break ends in confetti. In the tray he wakes up in the last minute before a break. In the app, numbers count up and he stands on the Today timeline. His room is interactive (poke him, switch the lamp, water the plant), and your badges are stickers on his corkboard.

## New in 0.4.2

Strict breaks. Five seconds into an eye break, touching the mouse or keyboard sends the countdown back to 20, and Specs catches you with a frown and a wagging finger. Keep at it for two minutes and the break counts as missed. Stand-up breaks are left alone. Settings → Reminders → "Strict breaks: restart on activity" turns it off.

## New in 0.4.1

A lighter build: less work while a card is up, one history read instead of two on the Today page, and no unused PNG decoder. Nothing you see changes.

## Status

Milestones M10 to M12 (Specs, streaks, badges, Wrapped) are done; see [SPEC.md](SPEC.md). Before that, M1 to M9 were done: the scaffold and installer, the timing engine (counts active minutes, holds reminders during fullscreen), the tray (live progress icon, pause and resume, Start with Windows), the reminder card (top-right, never takes focus, pauses while you type, snooze and skip), saved history (breaks and screen time kept in a local database), and the app window (Today timeline and totals, a five-week History calendar, every setting saved, Day/Night shared with the card, CSV export, delete, and a first-run Welcome), and a performance pass measured on Windows on every push (about 4 MB and no measurable CPU between breaks, cards on time; see [docs/perf.md](docs/perf.md)), and a security review with its fixes (no outside connections, checked in CI on every push; a clean uninstall; see [docs/security.md](docs/security.md)), and installer polish (a sharper icon at small sizes, the installer's own pictures, version and publisher in Windows' file details and Installed apps; install, reinstall over a running copy and uninstall are checked on Windows Server 2022 and 2025 on every push by `scripts/install_check.ps1`).

## Get the installer

Every push builds `Blink Assist_x.y.z_x64-setup.exe` on GitHub Actions. Open the latest **CI** run, scroll to **Artifacts**, and download **blink-assist-setup**. It installs for your user only and needs no admin rights. Until the installer is code-signed, Windows SmartScreen will warn you: choose **More info**, then **Run anyway**.

## Updates

From version 0.2.1, open **Settings → General** and click **Check for updates**. The app goes online only then, and installs a new version only if it carries the project's signature. Your history and settings stay as they are.

To publish a version (owner):

1. Bump `version` in `package.json` (and `src-tauri/Cargo.toml`), and write `docs/releases/vX.Y.Z.md`: it becomes the notes the app shows.
2. Push to `main` or `claude/amazing-galileo-ewcpfc`. When every check passes, CI makes the tag `vX.Y.Z` on that commit, builds and signs the installer, and publishes the release with `latest.json`. Nothing to click. (Pushing a tag `vX.Y.Z` by hand still works too.) A version that is already released, or older than the newest release, publishes nothing.

Signing needs the repository secret `TAURI_SIGNING_PRIVATE_KEY` (the private key of the public key in `src-tauri/tauri.conf.json`). Keep a backup of that key: without it, no further update can be signed.

## Develop

Requirements: Node 22 and the Rust stable toolchain. On Windows, WebView2 is already part of Windows 10 and 11.

Install dependencies:

```bash
npm install
```

Run the UI in a normal browser against a mock backend (fastest for design work):

```bash
npm run dev:web
```

Then open http://localhost:5173 and pick a window.

Run the real desktop app:

```bash
npm run tauri dev
```

To see a reminder without waiting 20 minutes, give a debug build a short interval (in seconds of use). Release builds ignore this:

```bash
BLINK_DEBUG_INTERVAL_S=15 npm run tauri dev
```

Browser tests for the reminder card (web mode):

```bash
npm run e2e
```

Checks:

```bash
npm run check && npm test
```

```bash
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

Build the installer (on Windows):

```bash
npx tauri build --bundles nsis
```

## Layout

- `src/windows/app/`: the dashboard window (Svelte 5)
- `src/windows/reminder/`: the reminder card (plain TypeScript, kept tiny)
- `src/lib/`: theme logic, API layer and its in-browser mock
- `src-tauri/`: the Rust core (tray, windows, commands)

## Licences

Geist font: SIL Open Font License 1.1, see `src/assets/fonts/OFL.txt`.
