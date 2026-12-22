# Blink Assist: specification

Status: **draft, waiting for design approval.** No product code gets written until the storyboard and prototype are approved.

Storyboard and clickable prototype: https://claude.ai/artifact/BMxDokn73rV2kvjprT4Pi6 (private to the owner)

---

## 1. Why this exists

The owner's eye prescription keeps rising. They want a small Windows tray app that follows the **20-20-20 rule**: after every 20 minutes of real screen time, a subtle card in the top-right corner asks them to look at something about 20 feet away for 20 seconds and blink slowly. Success means **no eye strain at the end of the day**, from an app that is so light and so quiet that they never think about uninstalling it.

### Goals
- Remind every 20 minutes of *active* use, based only on keyboard/mouse/pen activity.
- Stay silent when the user is away, and during fullscreen games, video and presentations.
- A premium, calm, subtle UI. Nothing cheap-looking, nothing that steals focus.
- Day and night themes for every window, including the reminder card: Match Windows, Day, Night, or Scheduled (night between two set times).
- Keep stats and history about breaks taken, snoozed and skipped, plus screen time.
- Use extremely little CPU, memory and disk, and have a small installer.
- Install with a proper Windows setup `.exe`. No batch files, scripts or portable folders.
- Make it secure, private and offline. It goes online only when you click "Check for updates".

### Non-goals (for v1)
- No webcam and no blink detection.
- No accounts, login, sync or cloud.
- No macOS or Linux builds. The core is kept portable, but only Windows ships.
- No automatic update checks. Updates are checked and installed only when you click.

### Anti-goals (fail even if it "works")
- It steals keyboard focus or interrupts typing.
- It sends anything off the PC, or records *what* the user types or which apps they use.
- It noticeably uses memory or CPU while idle, or pops up during a game or presentation.
- It looks like a generic template.

---

## 2. Behaviour (the rules)

All numbers are defaults the user can change in Settings.

| Rule | Default |
|---|---|
| Remind after this much active time | 20 min |
| Look-away length | 20 s |
| "Active" means OS input within the last | 60 s |
| Clock resets after no input for | 5 min |
| Snooze length | 5 min |
| Delay after leaving fullscreen before a held reminder shows | 10 s |
| Card gives up (logged *missed*) if input continues for | 2 min (with strict breaks: 2 min after the card appeared) |
| Stand-up break (off by default), after this much screen time | 2 h, lasting 2 min |
| Watching a video counts as screen time | on |

### Scheduler state machine (Rust, pure, testable with a fake clock)

```
          input resumes                     active_secs >= interval
  Idle  <---------------  Counting  ------------------------------->  (quiet?) --yes--> Held
   ^   no input >= 5 min    |  ^                                         | no               |
   |------------------------|  |                                         v                  | quiet ends + 10 s
                               |                                     Breaking <-------------|
         Paused(until) <-------+-- tray "Pause ..."                   |   |   |   |
         Snoozed(until) --------------------------------------------->|   |   |   |
                               ^  taken (countdown hits 0) -----------+   |   |   |
                               |  skipped -------------------------------+   |   |
                               |  missed (2 min of continuous input) --------+   |
                               +-- snoozed --> Snoozed(until) -------------------+
```

- **Counting:** checked every 5 s. Adds elapsed time only if the last input was under 60 s ago.
- **Idle:** reached after 5 min with no input. `active_secs` resets to 0. Lock screen, sleep and a jump in clock time all count as idle.
- **Held:** the reminder came due while a fullscreen/quiet state was active. It shows 10 s after that state ends.
- **Breaking:** the card is visible. The countdown ticks every 250 ms. With *pause on input* on (the default), any input in the last second pauses it. With *strict breaks* on (the default, v0.4.2), input that happens more than 5 s after an eye break's card appeared starts the countdown again from the full break; the countdown holds there while the input goes on, and each burst of input counts as one restart (shown on the card: Specs frowns and wags a finger, and the status says so in the chosen voice). Input in the first 5 s only pauses. A strict card still up 2 minutes after it appeared is *missed*. Stand-up breaks are never strict.
- Quiet detection uses `SHQueryUserNotificationState`: `QUNS_BUSY` (fullscreen app), `QUNS_RUNNING_D3D_FULL_SCREEN` (exclusive-mode game) and `QUNS_PRESENTATION_MODE`, if that setting is on. It never reads window titles or process names.
- `QUNS_QUIET_TIME` is ignored: Microsoft defines it as the first hour after a new account first signs in, not Do Not Disturb. Windows does not report Do Not Disturb / Focus through this call, and the only other source is undocumented. **Respecting Do Not Disturb is therefore not in v1** unless a documented way is found when testing on Windows.
- The scheduler's clock is `GetTickCount64`, the same clock as the last-input time; it keeps running through sleep, so waking up resets the count.
- Activity uses `GetLastInputInfo`. It only gives a timestamp of the last input. No keystrokes or mouse positions are ever read or stored.
- **Watching (v0.4.0):** with no input, the screen time still counts while any app asks Windows to keep the display on (video players and browsers do this while a video plays; music players don't). This is the single system-wide flag `ES_DISPLAY_REQUIRED` from `CallNtPowerInformation(SystemExecutionState)`, readable by a standard user; which app holds it is never read. Input still pauses a break's countdown while watching. Watching stops counting 4 hours after the last real input (a video left looping overnight, or an app that always keeps the screen on), and never counts while the PC is locked.
- **Away (v0.4.0):** a locked PC (`OpenInputDesktop` fails) or a running screen saver counts as away at once, so the clock resets as for a long idle.
- **Long holds (v0.4.0):** a break held back 30 minutes or more (a fullscreen movie) shows as a plain look-away titled "That was a long one", with how long the stretch was.
- **Stand-up break (v0.4.0):** off by default. After two hours of screen time, the next break is a two-minute stand-up break instead. Taking or skipping it starts the two hours again; snoozing keeps it due; being away resets it.
- **Break activities (v0.4.0):** every other card is a small exercise, in turn: blink-along (Specs blinks every 2 s and counts), near and far (thumb, then far away, every 5 s), a figure 8 traced by a dot, and palming. The plain look-away comes between them. Each card may show one eye fact; all 30 show before any repeats. The app numbers the cards it shows (in memory, starting from a time-based spot at launch); the card itself keeps no storage, which would cost WebView2 another process.

---

## 3. Approaches considered

| Approach | Idle memory | Installer | UI quality | Verdict |
|---|---|---|---|---|
| **Tauri 2 (Rust core + system WebView2, windows created on demand)** | ~5–15 MB with no window open; WebView2 only loads while a window is visible | ~3–6 MB | Full HTML/CSS, premium look | **Chosen** |
| Electron | 80–150 MB always (bundled Chromium) | 80+ MB | Same UI quality | Rejected: far too heavy |
| Native Rust UI (Slint/egui) | ~5 MB | ~3 MB | Possible but much harder to make premium; poor text rendering in egui | Fallback if WebView2 ever proves too heavy |
| C# / WPF or WinUI 3 | 40–70 MB (.NET runtime) | 2 MB + runtime | Good native look | Rejected: heavier at idle, and WinUI 3 packaging is painful |

**Why Tauri wins:** the part that is always running is a tiny native Rust process (tray icon, scheduler, SQLite). The web UI only exists while a window is on screen: the reminder card for about 20 s every 20 min, or the dashboard when opened. Each window is **destroyed** when it closes, so WebView2 memory is released.

---

## 4. Architecture

```
┌──────────────────── blink-assist.exe (always running, Rust) ────────────────────┐
│  scheduler.rs  ← pure state machine, ticked by a single background thread        │
│  activity.rs   ← Win32: GetLastInputInfo, SHQueryUserNotificationState           │
│  tray.rs       ← tray icon (pre-rendered ring frames), native context menu        │
│  store.rs      ← SQLite (rusqlite, bundled), one file in %LOCALAPPDATA%           │
│  windows.rs    ← creates / destroys the two webview windows on demand             │
│  commands.rs   ← the only IPC surface (validated, typed)                         │
└──────────────────────────────────────────────────────────────────────────────────┘
        │ create on demand, destroy on close                      │
        ▼                                                         ▼
  Reminder window (top-right card)                       App window (Today / History / Settings)
  vanilla TS + CSS, ~6 KB, no framework                  Svelte 5, hand-written CSS, SVG charts
  never takes focus, always on top                       normal window, closes to tray
```

### Key implementation decisions
- **First run**: after install, a small Welcome window explains the rule in three lines, points at the tray icon, offers *Start with Windows* (on) and a *Show me a reminder* preview. It is shown once and never again.
- **App window pages**: Today (day timeline with a Now marker, totals, this week), History (5-week calendar coloured by share of breaks taken, averages, best day, CSV), Settings (including *Restore 20-20-20 defaults*). Empty states on day one say what will appear and when.
- **Tray menu is native** (Windows draws it), so having a menu costs nothing. Left-click opens the dashboard. The tooltip shows "Next break in N min".
- **Tray icon**: a ring that fills over the 20 minutes (21 steps), a dashed ring when paused or idle, and a ring with a dot while a reminder is held. Light and dark versions follow the taskbar (`SystemUsesLightTheme`). The icons are drawn in Rust at 32 px rather than shipped as 46 PNG frames: smaller binary, and a redraw takes microseconds. It is only swapped when the step or taskbar colour changes.
- **Tray menu** (M3): the status line (also the tooltip), *Pause for 30 minutes / 1 hour / until tomorrow* (or *Resume reminders* while paused), *Open dashboard*, *Settings*, a *Start with Windows* checkbox, *Quit*. *Until tomorrow* means until 05:00 local time. *Take a break now* sits at the top of the menu (M4); *Today: N of M breaks* joins it with storage (M5).
- **UI thread rule**: the scheduler thread never waits on the UI thread. It posts its updates there in order, so a menu click and a tick can never freeze each other.
- **Reminder window**: transparent, frameless, `always_on_top`, `skip_taskbar`, `focused(false)`. It is also non-activating (`WS_EX_NOACTIVATE`, set through the `windows` crate if Tauri's focusable flag is not enough), so typing keeps going to the user's app. It appears on the monitor that holds the cursor, inside the work area (above the taskbar), DPI-aware. It is created about 3 s before it's due, while hidden, so it appears instantly.
- **Card lifecycle** (M4): created hidden when the card is under 8 s away, shown on time on the monitor under the cursor, updated every 250 ms, and destroyed when the break ends. Taken, snoozed and skipped breaks end with a small pill for 2.5 s ("Break taken. Next one in 20 minutes."); a missed card, or one hidden by fullscreen or a pause, just disappears. The card's buttons are its only commands (`reminder_snooze`, `reminder_skip`, `reminder_state`).
- **One background thread** sleeps between ticks (5 s while counting, 250 ms only while a card is visible). No async runtime is needed beyond what Tauri already uses.
- **Single instance** (`tauri-plugin-single-instance`). **Start with Windows** (an HKCU Run key written by `src-tauri/src/autostart.rs`, current user only, no admin rights).
- **Web testing mode**: `npm run dev:web` runs both UIs in a normal browser against a mock backend (`src/lib/api/mock.ts`), with a fake clock to fast-forward. Used for UI work and Playwright tests.
- **Day / night theme**: one set of colour tokens in `tokens.css`, swapped by a `data-theme="day|night"` attribute on the root, so switching costs nothing. *Match Windows* reads the system light/dark setting (Tauri `theme()` + `onThemeChanged`); *Scheduled* is checked by the scheduler's existing tick, so it adds no timers. The tray menu is native and follows the Windows taskbar theme by itself; tray icon frames ship in light and dark versions.
- **Font**: Geist, subset to Latin, one variable `woff2` file (~30 KB), bundled. No web font requests. Fallback stack: `Segoe UI Variable`, `Segoe UI`, `system-ui`.

---

## 5. Folder structure

```
Blink-Assist/
├── SPEC.md
├── README.md
├── package.json / package-lock.json
├── vite.config.ts                  # two entry points: reminder + app
├── tsconfig.json
├── src/
│   ├── windows/
│   │   ├── reminder/               # vanilla TS, no framework
│   │   │   ├── index.html
│   │   │   ├── main.ts
│   │   │   └── reminder.css
│   │   └── app/                    # Svelte 5
│   │       ├── index.html
│   │       ├── main.ts
│   │       ├── App.svelte
│   │       └── pages/ Today.svelte, History.svelte, Settings.svelte
│   ├── lib/
│   │   ├── api/  index.ts (invoke wrappers), mock.ts, types.ts
│   │   └── ui/   Switch.svelte, NumberField.svelte, DayTimeline.svelte, WeekBars.svelte
│   ├── styles/   tokens.css, base.css
│   └── assets/fonts/geist-latin.woff2
├── src-tauri/
│   ├── Cargo.toml / Cargo.lock
│   ├── tauri.conf.json
│   ├── capabilities/ app.json, reminder.json
│   ├── icons/       app icon + tray frames
│   ├── migrations/  001_init.sql
│   └── src/
│       ├── main.rs, lib.rs
│       ├── scheduler.rs   (+ unit tests, fake clock)
│       ├── activity.rs    (Win32; trait so tests use a fake)
│       ├── tray.rs, windows.rs, commands.rs
│       ├── store.rs, stats.rs, settings.rs, export.rs
└── .github/workflows/ci.yml        # test, audit, build the Windows installer
```

---

## 6. Data (one SQLite file, `%LOCALAPPDATA%\BlinkAssist\blink.db`)

```sql
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;

CREATE TABLE settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL            -- JSON scalar, validated in Rust on read and write
);

-- One row per reminder outcome.
CREATE TABLE breaks (
  id          INTEGER PRIMARY KEY,
  due_at      INTEGER NOT NULL,  -- unix ms when it came due
  shown_at    INTEGER,           -- null if never shown (e.g. missed while held)
  ended_at    INTEGER NOT NULL,  -- a row is written only when the break ends
  outcome     TEXT NOT NULL CHECK (outcome IN ('taken','snoozed','skipped','missed')),
  held_ms     INTEGER NOT NULL DEFAULT 0,  -- time spent waiting on fullscreen/DND
  paused_ms   INTEGER NOT NULL DEFAULT 0   -- countdown time paused by input
);
CREATE INDEX breaks_due_at ON breaks(due_at);

-- Stretches of active screen time (drives the day timeline and screen-time totals).
CREATE TABLE active_spans (
  id        INTEGER PRIMARY KEY,
  start_at  INTEGER NOT NULL,
  end_at    INTEGER NOT NULL     -- updated every 5 min while open, closed on idle; never moves back
);
CREATE INDEX active_spans_start ON active_spans(start_at);

CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);  -- schema_version, etc.
```

- Roughly 20–40 rows a day, so stats are computed by query. No rollup tables are needed.
- Retention (default 1 year) is pruned once at startup.
- How it is saved (M5): a `history` thread receives every engine update over a channel, so the scheduler and the UI thread never wait on the disk. A break is one insert when it ends. A stretch of activity (input within the last minute, gaps up to 70 s joined) is inserted when it starts; its end is saved every 5 minutes, when it closes, and on Quit. The Today page and the tray's *Today: N of M breaks taken* line read the totals back, using the open stretch's live end.
- *Due* counts breaks that ended taken, skipped or missed. A snooze is logged but not counted on its own, because the same break returns. The longest stretch is split where a taken break ended, and where activity stopped.
- The file is opened, checked and pruned on the history thread, never on the UI thread. Only a file SQLite reports as not a database or corrupt is renamed to `blink.db.damaged-<time>` (with its `-wal` and `-shm`, never deleted) and a fresh one started. Any other failure (locked by a scanner, disk full, no permission) leaves the file alone and the app runs that session without history; reminders always keep working. On Quit the journal is folded into the main file.
- Pruning counts the year back from the newest stored row when the clock reads later than it, so a wrong clock at startup cannot wipe history. A clock set back starts a new stretch and never shortens a saved one.
- Known limits, accepted for v1: a break held when the app quits leaves no row; a break snoozed and then abandoned (walked away, paused) counts as a snooze only; *Take a break now* counts as a due break. "Today" is the 24 hours from local midnight, so on the two daylight-saving change days it is off by an hour. Past days on History, and the streak, start at each day's own local midnight, so they are right across a change.
- The tray's *Today* line is refreshed when a break is saved and when the day changes.
- "Longest stretch without a break" and "days in a row above 75% taken" are derived in `stats.rs`.
- CSV export writes one row per break and per stretch of screen time (UTC times, ISO 8601) to a file the user picks. Delete wipes both tables, then compacts the file so nothing deleted stays on disk.
- Settings are one JSON object in the same file. Changing *Keep history for* to a shorter time asks first, then prunes older rows straight away.
- Delete also removes any `blink.db.damaged-*` copies, which hold old history too. Deleted rows are overwritten (`secure_delete`), not just marked free.
- First run means a brand-new file: no settings and no history. Only then is the Welcome shown (and saved as seen at once, however it is closed) and Start with Windows switched on. If the file cannot be opened, or history already exists from an earlier version, neither happens, so a locked file never undoes the user's choices.

### IPC commands (the whole surface)

| Command | Window allowed | Notes |
|---|---|---|
| `reminder_snooze`, `reminder_skip`, `reminder_state` | reminder | |
| `get_today` | app | Totals, the timeline (stretches and breaks) and the streak |
| `get_history(days)` | app | days ∈ 1..366, oldest first, today last |
| `get_settings` | app, welcome | |
| `set_settings(settings)` | app | The whole object; unknown fields refused, every number range-checked, night hours must be HH:MM |
| `restore_defaults` | app | Reminder timings and the quiet rule only; looks and data stay |
| `set_start_with_windows(on)` | app, welcome | |
| `take_break_now` | app, welcome | |
| `finish_welcome` | welcome | |
| `export_csv` | app | Opens the Windows save dialog; the app never picks a path itself |
| `delete_history` | app | Asks for confirmation in the UI first |
| `take_requested_page` | app | Which page the tray asked for |
| `get_progress` | app | Streak (with this week's free miss), badges earned, total breaks |
| `get_wrapped` | app | Last full Monday–Sunday week, for the Wrapped card |
| `save_image` | app | Raw PNG bytes only (checked, at most 8 MiB); opens the Windows save dialog |

Pause and resume are in the tray menu only, so they need no command. The "Take a break now" keyboard shortcut is registered from Rust (global-shortcut plugin); no window gets that plugin's permissions. Every window's commands are listed in its capability file (`capabilities/app.json` for the app window, `capabilities/welcome.json` for the Welcome, `capabilities/reminder.json` for the card). The Welcome can only read settings, switch Start with Windows, show a sample card and close itself; a test checks that neither it nor the card can reach history or change settings.

---

## 7. Performance budgets (targets; measured at M7, and fail the milestone if missed)

| Measure | Target |
|---|---|
| Memory, no window open | < 15 MB private working set |
| CPU, idle and counting | < 0.1 % average on a 4-core laptop; ≤ 1 timer wake every 5 s (measured as all context switches: < 2.5 per 5 s idle, < 6 counting with input) |
| Reminder card visible after due time | < 150 ms (pre-created) |
| Memory while the card is showing | < 135 MB, released within 5 s of it closing (was < 80 MB, then < 130 MB until v0.4.0; WebView2's own floor is about 112 MB, see docs/perf.md) |
| Installer size | < 8 MB (WebView2 is part of Windows 10/11; if missing, the installer fetches it) |
| Reminder bundle (JS+CSS) | < 14 KB gzipped (raised from 10 KB in v0.4.0 for the eye facts and break exercises) |
| App bundle (JS+CSS) | < 60 KB gzipped, excluding font |
| Disk writes | < 1 write/min on average |

Rust release profile: `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.

Every push measures these on Windows (CI job "Performance on Windows", `scripts/perf_windows.py`) and checks the bundle sizes (`scripts/check-bundles.mjs`). Method, results and the reasons for the two revised budgets: [docs/perf.md](docs/perf.md).

---

## 8. Security and privacy

- **No network, except when you check for updates.** Tauri has no HTTP or shell plugins, and there are no remote assets. CSP is `default-src 'self'; img-src 'self' data:; style-src 'self'; font-src 'self'; connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; form-action 'none'; frame-src 'none'`. Windows can load only the app's own pages. WebView2 runs with autofill lookups, background requests and link pings off. CI samples the sockets of the installed app and its WebView2 processes twice a second and fails on any connection to another computer. The one exception is the installer: on a PC without WebView2 (rare on Windows 10/11), it downloads it from Microsoft.
- **Updates, only on a click.** Settings → General → "Check for updates" asks GitHub for `latest.json` of this repository's newest release, over HTTPS. Nothing is checked at startup or on a timer, so CI's no-connections check still holds. "Install update" downloads the installer, checks its minisign signature against the public key built into the app, and only then runs it (per-user, passive, keeping history and settings), and the app reopens. An installer that doesn't match the signature is refused. The updater lives in Rust; only the app window may call it, and no window gets the updater plugin's own permissions. The signature also names the version, and the app refuses an installer signed for a different version than the one announced, so an old release can't be passed off as new. Releases are made by CI from a version tag, or when a new version reaches `main` or the work branch and every check passes (CI then makes the tag); the private key lives only in a repository secret (and the owner's backup) and is used in a signing step of its own, after the build, with no caches restored. A check gives up after 20 seconds, a download after 3 minutes, and the open stretch of screen time is saved before the installer closes the app.
- **Least-privilege capabilities**: each window gets only its own commands (see the table above). There is no filesystem plugin; the CSV export path comes from the native save dialog only.
- **Input validation in Rust** for every command. SQL is parameterized only.
- **Data at rest**: the database refuses files with triggers or views, or made by a newer version, and leaves them untouched. SQLite's defensive mode is on and the schema is untrusted. Deleted rows are zeroed, and the journal is emptied after every delete.
- **Privacy by construction**: only input *timestamps* and the OS "quiet" flag are read. There are no keystrokes, window titles or process lists.
- **Supply chain**: lockfiles are committed. In CI, `cargo deny` checks advisories, yanked crates, licences and sources (crates.io only) for the Windows build, `npm audit` checks the npm packages, and both also run weekly. Every CI action is pinned to a commit.
- **Installer**: NSIS, per-user install (no admin). Start with Windows writes only the current user's Run key. Uninstalling removes it, and when "Delete the application data" is ticked, also the history folder. CI checks this on every push.
- **Specs update (M10–M12)**: the keyboard shortcut is a system-wide hotkey registered in Rust, checked against a fixed pattern (Ctrl or Alt, then a letter, digit or F1–F12); it only takes a break, and windows cannot register their own. `save_image` takes raw bytes, refuses anything that is not a PNG or over 8 MiB, and writes only to a path from the save dialog. Copy image uses the browser clipboard locally. Badges, streaks and Wrapped are computed from the local database; the best streak, badges and the count of breaks in pruned history are kept there too, so pruning never takes them away, and Delete history resets them. Nothing new goes online.
- **v0.4.0**: the new signals are two yes/no flags (whether any app keeps the display on, and whether the desktop is locked or the screen saver runs); no app names or window titles are read. Personal records (best day, best week) are kept with the badges, so pruning never lowers them, and Delete history resets them. Which records were already cheered lives in the app window's local storage on this PC. Nothing new goes online.
- **Code signing**: an unsigned installer triggers a SmartScreen warning. Signing needs a certificate the owner buys; that's a later decision.
- The M8 security review, its findings and what was fixed: [docs/security.md](docs/security.md).

---

## 9. Milestones

Each milestone ends with its checks passing and a commit.

| # | Milestone | Done when |
|---|---|---|
| M0 | **Design approval** | Owner approves the storyboard and prototype (this gate) |
| M1 | Scaffold Tauri 2 + Vite + Svelte, release profile, CI on `windows-latest`, web mode with mock API | CI builds an empty installer; `npm run dev:web` shows the shell |
| M2 | Scheduler state machine + Win32 activity/quiet probe | Unit tests cover every transition with a fake clock |
| M3 | Tray: icon frames, native menu, tooltip, pause actions, single instance, autostart | Manual check on Windows; pause and resume work |
| M4 | Reminder card: non-activating window, countdown, blink cue, snooze/skip, pause on input, light/dark | Card never steals focus while typing in Notepad; Playwright test in web mode |
| M5 | Storage: migrations, logging, retention | Rust tests against a temporary database |
| M6 | App window: Today, History, Settings, CSV export, delete | Playwright tests in web mode; manual check on Windows |
| M7 | Performance pass against §7 | Numbers recorded in `docs/perf.md` |
| M8 | Security pass against §8 | Audits clean; review findings fixed |
| M9 | Installer polish: icons, version info, uninstaller | Installs and uninstalls cleanly on fresh Windows 10 and 11 (CI: Windows Server 2022 and 2025, the closest GitHub offers; the owner checks a real PC) |
| M10 | Specs on the reminder card: moods, outfits, time of day, voices (Calm, Bestie, Unhinged), breathing ring, break-now shortcut | Vitest and Playwright cover moods and voices; shortcut checked in Rust |
| M11 | Streaks with a free weekly miss, 14 badges, the Specs page and wardrobe, weekly Wrapped card | Rust tests for streaks, badges and Wrapped; Playwright for the pages |
| M12 | Specs in the tray icon, docs, review, release v0.3.0 | CI green; release published |
| M13 | Break exercises, eye facts, stand-up break, watching and away detection, personal records, Sunday recap, Specs' room; release v0.4.0 | Rust, Vitest and Playwright tests; CI green; release published |
| M14 | Strict breaks: input after a 5 s grace restarts an eye break; release v0.4.2 | Rust and Playwright tests; CI green; release published |
| M15 | A livelier Specs: eyes follow the pointer, escalating moods on restarts, greetings, a daily prop, the end cheer, a wake-up tray icon, count-ups, an interactive room and stickers; release v0.5.0 | Rust, unit and Playwright tests; card bundle under 14 KB; CI green; release published |

**Build note:** this cloud workspace is Linux. The Windows installer is built and tested by GitHub Actions on a Windows runner, and the owner tests it on their PC.

---

## 10. Calls made for the owner to check

- Windows 10/11 only for v1.
- **Pause on input** is on by default, so a break only counts if the user actually looks away.
- A card ignored for 2 minutes of continuous input disappears and is logged as **missed**. With **strict breaks** (on by default from v0.4.2), any input after a 5 s grace starts an eye break's 20 seconds again, and the card is missed 2 minutes after it appeared.
- Fullscreen reminders are **held, not dropped**. They show 10 s after leaving fullscreen.
- Windows Do Not Disturb / Focus sessions are **not** detected in v1 (no documented way to read them; see section 2). Fullscreen, games and presentations are.
- The tray menu is native for zero overhead, styled by Windows rather than custom.
- The Day/Night choice (title-bar switch and Appearance setting) is saved in settings and shared with the reminder card (M6), so it survives closing the window.
- Appearance defaults to Match Windows. The Day/Night switch in the window title bar is a quick override; Scheduled night defaults to 19:00 to 07:00.
- Geist is the typeface (bundled, about 30 KB).
- Sound cues are on by default (Settings → Sounds turns them off). Four short clips, loud enough to notice (peak -1 dBFS), made from the owner's effects by `scripts/make_sounds.sh`: the card appears (a soft riser: look away), the countdown starts after you stop typing (a liquid click, only if that comes later than 1.5 s after the card), the break is done (a ding: look back), and you snoozed or skipped (a click). A missed card, or one hidden by fullscreen or a pause, is silent. They are built into the program (about 270 KB) and played by Windows (`PlaySound`), so they cost nothing until they play and the web page's autoplay rules never silence them. Settings → "Play test sound" plays the card's sound at once, even with Sounds off, and says when Windows could not play it (no working output device), or where to look if it played but was not heard (Volume mixer).
