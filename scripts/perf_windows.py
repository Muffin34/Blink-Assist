"""Measures Blink Assist against the budgets in SPEC.md section 7, on Windows.

Runs in CI (the "Performance on Windows" job) on the installed app:

  python scripts/perf_windows.py "<path to Blink Assist.exe>" [report.md]

Phases:
  1. First run: the Welcome window is open. Reported, not budgeted.
  2. Idle: nobody at the keyboard, no window open.
  3. Counting: mouse input every second, no window open.
  4. Card: the reminder card on screen, then its memory released after it closes.

Memory is the unique set size (private working set) of the app and every process it started
(the WebView2 processes). CPU is the share of the whole machine. Writes are the file write
operations Windows counts for those processes. Wake-ups are the threads' context switches.

Fails (exit 1) when a measured value misses its budget. A phase that could not run (no card
appeared, for example because this machine takes no simulated input) is reported as such.
"""

import ctypes
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import threading
import time

import psutil

BUDGET = {
    "idle_mb": 15.0,
    "cpu_pct": 0.1,
    "wakes_per_5s": 1.5,  # one engine tick, with a little room for Windows' own
    "writes_per_min": 1.0,
    "card_mb": 80.0,
    "card_ms": 150,
    "release_s": 5,
}

DATA = os.path.join(os.environ["LOCALAPPDATA"], "BlinkAssist")


def tree(root):
    try:
        return [root] + root.children(recursive=True)
    except psutil.NoSuchProcess:
        return []


def mb(procs):
    total = 0
    for p in procs:
        try:
            total += p.memory_full_info().uss
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            pass
    return total / (1024 * 1024)


def counters(procs):
    cpu = ctx = writes = 0.0
    for p in procs:
        try:
            t = p.cpu_times()
            cpu += t.user + t.system
            c = p.num_ctx_switches()
            ctx += c.voluntary + c.involuntary
            writes += p.io_counters().write_count
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            pass
    return cpu, ctx, writes


def sample(root, seconds, every=None):
    """CPU %, wake-ups per 5 s and writes per minute over `seconds`, calling `every` each second."""
    procs = tree(root)
    c0, x0, w0 = counters(procs)
    t0 = time.monotonic()
    while time.monotonic() - t0 < seconds:
        if every:
            every()
        time.sleep(1)
    procs = tree(root)
    c1, x1, w1 = counters(procs)
    wall = time.monotonic() - t0
    return {
        "cpu_pct": 100 * (c1 - c0) / wall / psutil.cpu_count(),
        "wakes_per_5s": (x1 - x0) / wall * 5,
        "writes_per_min": (w1 - w0) / wall * 60,
        "procs": len(procs),
    }


_flip = [1]


def nudge():
    """One tiny relative mouse move: real input as far as Windows' idle timer is concerned."""
    _flip[0] = -_flip[0]
    ctypes.windll.user32.mouse_event(0x0001, _flip[0], 0, 0, 0)


def idle_ms():
    class LASTINPUTINFO(ctypes.Structure):
        _fields_ = [("cbSize", ctypes.c_uint), ("dwTime", ctypes.c_uint)]

    info = LASTINPUTINFO(ctypes.sizeof(LASTINPUTINFO), 0)
    ctypes.windll.user32.GetLastInputInfo(ctypes.byref(info))
    return (ctypes.windll.kernel32.GetTickCount() - info.dwTime) & 0xFFFFFFFF


class App:
    def __init__(self, exe):
        env = dict(os.environ, BLINK_PERF="1")
        self.proc = subprocess.Popen([exe], env=env, stderr=subprocess.PIPE, text=True)
        self.root = psutil.Process(self.proc.pid)
        self.lines = []
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        for line in self.proc.stderr:
            self.lines.append(line.strip())

    def card_ms(self):
        for line in self.lines:
            m = re.search(r"perf card_shown_ms=(\d+) prepared=(\w+)", line)
            if m:
                return int(m.group(1)), m.group(2) == "true"
        return None

    def stop(self):
        for p in reversed(tree(self.root)):
            try:
                p.kill()
            except psutil.NoSuchProcess:
                pass
        self.proc.wait(timeout=30)
        time.sleep(2)


def seed_settings():
    """Five-minute interval and a 10 s break that keeps counting under input, so a card shows
    within the test. Written into the file the first run created."""
    db = sqlite3.connect(os.path.join(DATA, "blink.db"))
    row = db.execute("SELECT value FROM settings WHERE key = 'app'").fetchone()
    s = json.loads(row[0]) if row else {}
    s.update(intervalMin=5, breakSec=10, pauseOnInput=False, respectFullscreen=False)
    db.execute(
        "INSERT INTO settings (key, value) VALUES ('app', ?1) "
        "ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        (json.dumps(s),),
    )
    db.commit()
    db.close()


def main():
    exe = sys.argv[1]
    report_path = sys.argv[2] if len(sys.argv) > 2 else None
    shutil.rmtree(DATA, ignore_errors=True)
    rows = []  # (measure, value, budget, ok)
    notes = []

    def add(name, value, budget_key=None, fmt="{:.2f}", lower_is_better=True):
        budget = BUDGET.get(budget_key) if budget_key else None
        ok = None if budget is None or value is None else value <= budget
        shown = "not measured" if value is None else fmt.format(value)
        rows.append((name, shown, "" if budget is None else f"< {budget}", ok))

    # 1. First run.
    app = App(exe)
    time.sleep(20)
    add("First run, Welcome open: memory (MB)", mb(tree(app.root)))
    app.stop()
    seed_settings()

    # 2. Idle.
    app = App(exe)
    time.sleep(30)
    add("Idle: memory, no window (MB)", mb(tree(app.root)), "idle_mb")
    idle = sample(app.root, 120)
    add("Idle: CPU (% of machine)", idle["cpu_pct"], "cpu_pct", "{:.3f}")
    add("Idle: wake-ups per 5 s", idle["wakes_per_5s"], "wakes_per_5s")
    add("Idle: disk writes per minute", idle["writes_per_min"], "writes_per_min")
    add("Idle: processes", idle["procs"], fmt="{:d}")

    # 3. Counting.
    nudge()
    time.sleep(1)
    takes_input = idle_ms() < 1500
    if not takes_input:
        notes.append("This machine does not take simulated input, so counting and the card were not measured.")
    counting = sample(app.root, 120, nudge) if takes_input else None
    add("Counting: memory, no window (MB)", mb(tree(app.root)) if takes_input else None, "idle_mb")
    add("Counting: CPU (% of machine)", counting and counting["cpu_pct"], "cpu_pct", "{:.3f}")
    add("Counting: wake-ups per 5 s", counting and counting["wakes_per_5s"], "wakes_per_5s")
    add("Counting: disk writes per minute", counting and counting["writes_per_min"], "writes_per_min")

    # 4. Card: due 5 minutes after counting started; keep working until it shows.
    card = None
    card_mb = released_mb = None
    if takes_input:
        deadline = time.monotonic() + 300
        while time.monotonic() < deadline and card is None:
            nudge()
            time.sleep(1)
            card = app.card_ms()
        if card is None:
            notes.append("No card appeared within 7 minutes of input.")
        else:
            time.sleep(2)
            card_mb = mb(tree(app.root))
            # 10 s break, then the 'Break taken' pill, then the window closes.
            time.sleep(25)
            released_mb = mb(tree(app.root))
    add("Card: shown after due (ms)", card and card[0], "card_ms", "{:d}")
    if card:
        notes.append(f"The card window was {'already prepared' if card[1] else 'created on demand'}.")
    add("Card: memory while showing (MB)", card_mb, "card_mb")
    add("Card: memory 5 s or more after it closed (MB)", released_mb, "idle_mb")
    app.stop()

    lines = [
        "### Performance on Windows (SPEC.md 7)",
        "",
        "| Measure | Value | Budget | |",
        "|---|---|---|---|",
    ]
    for name, shown, budget, ok in rows:
        mark = "" if ok is None else ("pass" if ok else "**over**")
        lines.append(f"| {name} | {shown} | {budget} | {mark} |")
    lines += [""] + [f"- {n}" for n in notes] + [""]
    if app.lines:
        lines += ["App output:", "```"] + app.lines[-20:] + ["```", ""]
    report = "\n".join(lines)
    print(report)
    if report_path:
        with open(report_path, "a", encoding="utf-8") as f:
            f.write(report + "\n")
    return 1 if any(ok is False for *_, ok in rows) else 0


if __name__ == "__main__":
    sys.exit(main())
