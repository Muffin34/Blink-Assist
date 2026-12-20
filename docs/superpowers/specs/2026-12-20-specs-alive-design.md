# Specs: making Blink Assist feel alive (v0.3.0)

Approved by the owner on 2026-12-20 ("Looks right, go ahead and build it").

## Why

The app works, but it reads like a utility. The owner wants it fun, alive and appealing to a Gen Z
audience, while staying light, private and offline. Tone: **premium with a wink**.

## What gets built

1. **Specs, the mascot.** A round blue character with big glasses (Duolingo's shape rules: circles
   and rounded shapes only, few colours, eyes low on the face, off-centre mouths). One hand-written
   SVG shared by the card, the app window and the Wrapped image. Moods: away (looks off to the side,
   points), peek (you moved the mouse), done (cheers, confetti), skip (teary), snooze (sleepy),
   hello (waves). After about 10 pm he wears a nightcap.
2. **Reminder card.** Specs replaces the line-art eye and reacts live. Each break shows a random eye
   prompt ("Find something green far away"). The hills follow the time of day (morning, day,
   evening, night with a moon), with snow in December. A soft sparkle when a break is taken. An
   optional breathing ring (off by default). Still under reduced motion.
3. **Voices.** Calm, Bestie (default) and Unhinged, chosen in Settings. They change the card's and
   the Today page's words only.
4. **Streaks.** A good day is three in four breaks taken. Days with fewer than 3 breaks due are
   skipped, not failed. One free miss per calendar week (Monday to Sunday), shown as a bandage on
   the flame.
5. **Specs grows with you.** Unlocks from the best streak ever: 3 days frame colours, 7 a beanie,
   14 a scarf, 30 a desk plant that grows with the current streak, 100 golden frames. Achievement
   unlocks: "Night owl, but responsible" gives nightcap colours, "Zero skips Monday" gives
   sunglasses. About 12 funny achievements, shown as badges. A new **Specs** page to dress him.
6. **Today greeting.** Specs and one line in the chosen voice.
7. **Tray face.** The tray icon becomes a tiny Specs face that gets sleepier as a break gets
   overdue; paused and quiet states keep their meaning.
8. **Weekly Wrapped.** From Monday, a designed card for last week: rest time, best streak, peak
   screen hour, Specs in his outfit. Copy image and Save image. Nothing is uploaded.
9. **Take a break now** from the tray (exists) and a global shortcut, Ctrl+Alt+B by default,
   changeable or off, using the official Tauri global-shortcut plugin.
10. After the release: a one-page GitHub Pages site and a 15-second vertical demo video.

## Approaches considered

- **Mascot as hand-written SVG (chosen)** versus a Lottie/Rive animation runtime (adds a library
  and weight) or bitmap sprites (blurry at different scales, many files). SVG with CSS animation
  costs almost nothing and is already how the app draws.
- **Streaks and achievements in Rust from stored history (chosen)** versus a new table of earned
  badges. Recomputing from history keeps one source of truth, survives "delete history" correctly
  (everything resets) and needs no migration. History is at most a few thousand rows.
- **Outfit and voice saved in the existing settings value (chosen)**; no new table.

## Constraints

- Nothing goes online; no new network use. One new dependency only: `tauri-plugin-global-shortcut`
  (official), registered from Rust, with no permission given to any window.
- Light: no new background timers in idle; the tray face is drawn only when it changes.
- Reduced motion: every animation stops; Specs stays still in the matching pose.
- The CSP stays as it is (`style-src 'self'`): no inline style attributes in injected markup.
- Unlocks are a game, not a security boundary: the window may save any known outfit item; the app
  only offers unlocked ones.

## Left to the builder

Copy for each voice, the exact achievement list, colours of unlockables, the Wrapped layout.
