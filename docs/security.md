# Security review (M8)

An independent review read the whole app: the Rust core, both front ends, the
capabilities, the installer and CI. It looked for ways the app could leak data, be misused
or be broken. Nothing high-severity was found. This page lists what it checked, what was
fixed, and what was deliberately left as it is.

## Who could attack, and how

- **A web page.** The app loads no remote content. Its windows can load only the app's own pages, and none of them can reach another window's commands.
- **A crafted file.** The two files that matter are the history database and the CSV the app writes.
- **Another program running as you.** Such a program can already do anything you can, including reading the database. Protection against it is defence in depth only.
- **A tampered download.** The installer is not code-signed yet (SPEC.md 8). In-app updates are signed with the project's own key and checked before they run (below).

## Fixed in M8

| Finding | Severity | Fix |
|---|---|---|
| Uninstalling with "Delete the application data" ticked left the history database behind: Tauri's uninstaller only removes the folder named after the bundle id. | Medium | An uninstall hook (`src-tauri/windows/hooks.nsh`) removes `%LOCALAPPDATA%\BlinkAssist` and Task Manager's startup record. CI uninstalls the app after every Windows run and fails if anything is left. |
| SPEC.md promised dependency audits in CI, but none ran. | Medium | A "Supply chain" CI job runs `cargo deny` (rules in `src-tauri/deny.toml`) on every push. `npm audit` runs in the web job. Both also run weekly. Every action is pinned to a commit. |
| The autostart plugin tried the machine-wide Run key first. An app started once "as administrator" could leave a machine-wide entry, pointing into a user-writable folder, that neither the toggle nor the uninstaller removes. | Low–medium | The plugin is gone. `src-tauri/src/autostart.rs` writes only the current user's Run key, quotes the path, and respects "Disabled" set in Task Manager. |
| The uninstaller could forget a "Disabled" set in Task Manager during an update, so the app would start at sign-in against your choice. | Low | Task Manager's record is removed only on a real uninstall, like the entry itself. |
| The database's own rules ran once before the hardening settings were on. | Low | The hardening is set on every connection before it reads anything; nothing is written before the file is checked. |
| A window could be navigated to a remote page. Nothing does that today, but nothing stopped it either. | Low | Every window allows only the app's own pages (`allowed_page`, tested): exactly `http://tauri.localhost`, the one form WebView2 serves from inside the app. Look-alikes that would reach a local server instead (`https://`, `user@tauri.localhost`) are refused. The CSP also forbids plug-ins, `<base>`, form posts and frames. |
| WebView2 could make background requests: autofill lookups, link pings, component checks. | Low | Every window runs with autofill off, `--disable-background-networking`, `--no-pings` and `AutofillServerCommunication` off. CI checks the sockets of the app and its WebView2 processes twice a second throughout the test and fails on any connection to another computer. It is a sample: a connection shorter than half a second, or unconnected UDP, could slip between looks. |
| A tampered database could hide SQL in triggers or views that run inside the app's queries, or a newer version's file could be changed by an older app. | Low | The app refuses such files and leaves them untouched; history is then off for that session. SQLite's defensive mode is on and its schema untrusted (tested). |
| Pruning old history zeroed rows in the database but left copies in its journal until quit. | Low | The journal is emptied right after any prune that deleted rows, and capped at 4 MB. |
| A plain `cargo build --release` makes a development build that loads `localhost:5173` with the looser CSP. | Info | Such a build now fails to compile. Releases come only from `tauri build`. |
| WebView2's browser menu and keys (Back, Reload, Save as, Print) worked in the app's windows. | Info | Both are off. Text fields keep cut, copy and paste. |

## Checked and sound

- **Commands.** All 14 commands are listed in the app manifest and granted per window, matching the table in SPEC.md 5. The plug-ins' own commands are granted to no window. No window can emit events. Tests check that the Welcome window and the card cannot reach history or settings.
- **Input.** Every command's input is checked in Rust:
  - Typed settings reject unknown fields, and each value is range-checked.
  - Times are strict `HH:MM`.
  - History length must be 1 to 366 days.
  - The card's commands take no input.
- **Crashes.** No input from a window or the database can make the app panic.
- **SQL.** Every query is parameterized.
- **CSV export.** Every cell is a date, a number or a fixed word, so a spreadsheet formula cannot be injected. The path comes only from the native save dialog.
- **Page content.** The windows build no HTML from data. The only `innerHTML`/`{@html}` is Specs' SVG, built from fixed shapes and colour names checked against a list (see the Specs update below). The card sets text only.
- **CSP.** It has no `unsafe-inline` and no `unsafe-eval`.
- **WebView defaults.** The prototype is frozen. Developer tools are off in release builds. New windows and file drops are refused.
- **Unsafe code.** All Windows calls in unsafe Rust pass correctly sized buffers and leak no handles.
- **Single instance.** A second launch only opens the dashboard; its arguments are ignored.
- **CI.** Its token is read-only, it never runs pull-request code with secrets, and no untrusted text reaches a shell command.
- **Audits at review time.** `cargo deny`: no advisories against the Windows build. `npm audit`: 0 vulnerabilities.

## Accepted, with reasons

- **Destructive actions are confirmed in the web page, not natively.** Deleting history and shortening the retention period both ask first, but in the app's own window. A second, native dialog would only help if a script could be injected into that window. The CSP, the lack of dynamic HTML and the navigation lock rule that out, and two dialogs in a row would be worse for you.
- **Events can be heard by every window.** Tauri delivers an event to any window listening for its name. The payloads are not sensitive: today's state, a page name, the theme. Nothing private goes through events.
- **The installer may download WebView2.** On a PC without it (rare on Windows 10/11), the installer fetches Microsoft's bootstrapper from Microsoft's own address. After that, the app itself never connects anywhere.
- **Not signed yet.** A signed installer needs a certificate you buy. Until then, Windows shows a SmartScreen warning, and the installer from a CI run is the one to trust.
- **Other programs running as you** can read the database and the install folder, as with any per-user app. BitLocker (Windows device encryption) protects the files if the PC is lost or stolen.

## The update button (added after M9)

- **It only goes online when you click.** Nothing runs at startup or on a timer, so the
  installed app still makes no connections on its own (CI checks this on every push).
- **A download that isn't ours is refused.** Every release installer is signed in CI with the
  project's private minisign key. The app holds the matching public key and checks the
  signature before it runs anything. A changed release, a hijacked download or a fake
  server all fail this check. HTTPS on top keeps the download private.
- **An old release can't be passed off as new.** The signature names the version it was made
  for, and the app refuses an installer whose signed version differs from the one announced.
- **No build step sees the key.** CI builds first, then signs in a separate step that runs only
  the signer, with no caches restored.
- **Only the app window can ask for it**, through two commands of our own. No window gets
  the updater plugin's permissions, and a test fails the build if one does.
- **Accepted:** whoever holds the private key can ship an update. It lives only in a GitHub
  repository secret and the owner's own backup. If it leaks, make a new key pair, release a
  version with the new public key, and install that version by hand once.
- **Accepted:** a check tells GitHub your IP address and that you use Blink Assist, as any
  download does. No history, settings or identifier is sent.


## The Specs update (v0.3.0)

- **The keyboard shortcut.** "Take a break now" is a system-wide hotkey registered from Rust
  with the global-shortcut plugin. Its text must match Ctrl or Alt, optional Shift and Win, and
  one letter, digit or F1 to F12, checked in Rust before it is saved. Ctrl+Alt with a letter or
  digit also needs Shift, because Ctrl+Alt is AltGr on many keyboards and would otherwise take
  away a character people type (the default is Ctrl+Alt+Shift+B). Registering and removing it
  happen on the main thread, where the plugin's key handler runs, so they can't deadlock. Pressing it can only start
  a break. No window gets the plugin's permissions, and a test fails the build if one does. It
  reads no keys other than its own combination.
- **Saving the Wrapped picture.** `save_image` takes raw bytes, not JSON, refuses anything that
  does not start with the PNG signature or is over 8 MiB, and writes only to the path the
  Windows save dialog returns.
- **Copying it.** Copy image puts the picture on your own clipboard. Nothing is uploaded.
- **Streaks, badges and Wrapped** are worked out from the history already on your PC. Specs'
  pictures are built in the app from fixed shapes; the one `{@html}` in the app renders that
  fixed SVG, with no text from data in it.
- **Still no outside connections**, apart from the update button.
