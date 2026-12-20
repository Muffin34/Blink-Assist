# Specs alive (v0.3.0) Implementation Plan

> **For agentic workers:** executed natively in this session, one reviewer subagent per milestone.

**Goal:** Ship the approved "Specs" update (see the spec) as v0.3.0.

**Architecture:** `src/lib/specs.ts` draws Specs as an SVG string from a mood and an outfit; the
card, the app pages and Wrapped all use it. `src-tauri/src/progress.rs` works out streaks,
achievements and unlocks from the per-day facts the history already gives. Voice and outfit live in
`Settings`.

**Spec:** docs/superpowers/specs/2026-12-20-specs-alive-design.md

## Global constraints

- No network use; one new crate, `tauri-plugin-global-shortcut`, with no window permissions.
- `prefers-reduced-motion` stops every animation.
- No inline `style=` in markup (CSP `style-src 'self'`); use classes or CSSOM.
- Settings keep loading field by field; old saved settings gain the new defaults.

## Review focus

1. Old saved settings without `voice`/`outfit`/`shortcut` load with defaults.
2. A history with no breaks (fresh install) gives zero streak, no badges, no crash.
3. A week with two bad days: only one is forgiven.
4. A shortcut string that does not parse, or one Windows refuses, is reported, never a crash.
5. Reduced motion shows a still Specs on the card and in the app.

## M10: Specs and the card

- `src/lib/specs.ts`: `specsSvg(opts: { mood: Mood; outfit?: Outfit; night?: boolean; size?: number; idPrefix?: string }): string`.
  Tests: each mood renders, outfit layers appear only when set, no `style=` in output.
- `src/lib/voice.ts`: card title, pill text and Today greeting per voice; `eyePrompt(rand)`.
- Card: Specs top-left, moods from `CardState` (run, paused, done outcome); time-of-day class on
  the card from the local hour; snow in December; sparkle and confetti on taken; breathing ring.
- Settings: `voice`, `breathing`, `outfit` in Rust and TS, field-by-field loading, UI in Settings.
- `CardState` gains `voice`, `breathing`, `outfit` (filled by `with_look`).

## M11: Progress

- `stats.rs`: `DayTotals` gains `skipped`, `late_taken` (taken at or after 22:00), `early_taken`
  (before 07:00).
- `progress.rs`: `streak_with_free_miss(days, weekdays) -> Streak { current, best, bandaged }`,
  `achievements(...) -> Vec<Badge>`, `unlocks(best, badges) -> Vec<Item>`.
- Command `get_progress` and the **Specs** page (dress-up, badges, streak); Today greeting + flame.

## M12: Wrapped, tray face, shortcut

- `get_wrapped` (last full week Monday to Sunday): rest minutes, breaks taken, best streak, peak hour.
- Wrapped card drawn to a canvas; Copy image (clipboard) and Save image (`save_image` command with
  a save dialog, PNG only, size-capped).
- Tray icon: a Specs face; eyes droop with overdue time.
- Global shortcut from settings (`shortcut`, default `Ctrl+Alt+B`, empty = off).

## Release

Docs (README, SPEC, security), `docs/releases/v0.3.0.md`, version 0.3.0, CI green, owner publishes.
