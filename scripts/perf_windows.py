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
operations Windows counts for those processes. Wake-ups are every context switch of their threads, also reported per thread.

Fails (exit 1) when a measured value misses its budget. Budgets and results: docs/perf.md. A phase that could not run (no card
appeared, for example because this machine takes no simulated input) is reported as such.
"""

import ctypes
import ctypes.wintypes as wt
import json
import os
import re
import shutil
import sqlite3
import struct
import subprocess
import sys
import threading
import time

import psutil

BUDGET = {
    "idle_mb": 15.0,
    "cpu_pct": 0.1,
    # Every context switch of every app thread, not only timer wake-ups: the app's own
    # timer wakes once per 5 s, and Windows adds switches around it (docs/perf.md).
    "idle_wakes_per_5s": 2.5,
    "counting_wakes_per_5s": 6.0,  # with mouse input every second
    "writes_per_min": 1.0,
    "card_mb": 135.0,  # WebView2's own floor is about 112 MB; raised from 130 in v0.4.0 (docs/perf.md)
    "card_ms": 150,
    "release_s": 5,
    "remote_connections": 0,  # nothing leaves the computer (SPEC.md 8)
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


def breakdown(procs):
    """Memory per process, by WebView2 role (its --type= switch), largest first."""
    out = {}
    for p in procs:
        try:
            cmd = " ".join(p.cmdline())
            m = re.search(r"--type=([\w-]+)", cmd)
            role = m.group(1) if m else ("browser" if "webview" in p.name().lower() else p.name())
            if role == "utility":
                u = re.search(r"--utility-sub-type=([\w.]+)", cmd)
                role += f" ({u.group(1).split('.')[-1]})" if u else ""
            out[role] = out.get(role, 0) + p.memory_full_info().uss / (1024 * 1024)
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            pass
    return sorted(out.items(), key=lambda kv: -kv[1])


def threads(pids):
    """Context switches of every thread of `pids`: {(pid, tid): (name, switches)}.

    Read with NtQuerySystemInformation(SystemProcessInformation), the one place Windows
    reports them per thread; names come from GetThreadDescription (set by Rust for named
    threads)."""
    ntdll, k32 = ctypes.windll.ntdll, ctypes.windll.kernel32
    size = 1 << 20
    while True:
        buf = ctypes.create_string_buffer(size)
        need = ctypes.c_ulong()
        status = ntdll.NtQuerySystemInformation(5, buf, size, ctypes.byref(need))
        if status == 0:
            break
        if status & 0xFFFFFFFF != 0xC0000004:  # STATUS_INFO_LENGTH_MISMATCH
            return {}
        size = max(size * 2, need.value + 65536)
    k32.OpenThread.restype = wt.HANDLE
    k32.GetThreadDescription.argtypes = [wt.HANDLE, ctypes.POINTER(ctypes.c_wchar_p)]
    out = {}
    off = 0
    while True:
        next_off, count = struct.unpack_from("<II", buf, off)
        pid = struct.unpack_from("<Q", buf, off + 80)[0]
        if pid in pids:
            for i in range(count):
                t = off + 256 + i * 80
                start = struct.unpack_from("<Q", buf, t + 32)[0]
                tid = struct.unpack_from("<Q", buf, t + 48)[0]
                switches = struct.unpack_from("<I", buf, t + 64)[0]
                name = ""
                h = k32.OpenThread(0x0800, False, tid)
                if h:
                    desc = ctypes.c_wchar_p()
                    if k32.GetThreadDescription(h, ctypes.byref(desc)) >= 0 and desc.value:
                        name = desc.value
                    if desc:
                        k32.LocalFree(desc)
                    k32.CloseHandle(h)
                out[(pid, tid)] = (name or f"unnamed @{start:#x}", switches)
        if next_off == 0:
            return out
        off += next_off


def busiest(before, after, wall, top=8):
    """The threads that woke most between two `threads` readings, per 5 s."""
    rows = []
    for key, (name, n) in after.items():
        d = n - before.get(key, (name, n))[1]
        if d > 0:
            rows.append((d / wall * 5, name, key))
    rows.sort(reverse=True)
    return [f"{name} (pid {key[0]}): {rate:.2f}" for rate, name, key in rows[:top]]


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
    th0 = threads({p.pid for p in procs})
    t0 = time.monotonic()
    while time.monotonic() - t0 < seconds:
        if every:
            every()
        time.sleep(1)
    procs = tree(root)
    c1, x1, w1 = counters(procs)
    wall = time.monotonic() - t0
    th1 = threads({p.pid for p in procs})
    return {
        "threads": busiest(th0, th1, wall),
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


REMOTE = set()  # (process, address, port) of every connection to another computer
READS = [0]  # successful socket reads, so a watcher that could read nothing fails the run


def is_local(ip):
    return ip.startswith("127.") or ip in ("::1", "0.0.0.0", "::") or ip.startswith("::ffff:127.")


def watch_network(app):
    """Every half second while the app runs: any TCP or UDP socket of the app or its WebView2
    processes that talks to an address outside this computer."""
    while app.proc.poll() is None:
        for p in tree(app.root):
            try:
                conns = p.net_connections(kind="inet")
                READS[0] += 1
                for c in conns:
                    if c.raddr and not is_local(c.raddr.ip):
                        REMOTE.add((p.name(), c.raddr.ip, c.raddr.port))
            except (psutil.NoSuchProcess, psutil.AccessDenied):
                pass
        time.sleep(0.5)


class App:
    def __init__(self, exe):
        env = dict(os.environ, BLINK_PERF="1")
        self.proc = subprocess.Popen([exe], env=env, stderr=subprocess.PIPE, text=True)
        self.root = psutil.Process(self.proc.pid)
        self.lines = []
        threading.Thread(target=self._read, daemon=True).start()
        threading.Thread(target=watch_network, args=(self,), daemon=True).start()

    def _read(self):
        for line in self.proc.stderr:
            self.lines.append(line.strip())

    def closed(self):
        return any(line == "perf card_closed" for line in self.lines)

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
    """A five-minute interval and a 10 s break, so a card shows within the test. Every other
    setting keeps its default. Written into the file the first run created."""
    db = sqlite3.connect(os.path.join(DATA, "blink.db"))
    row = db.execute("SELECT value FROM settings WHERE key = 'app'").fetchone()
    s = json.loads(row[0]) if row else {}
    s.update(intervalMin=5, breakSec=10)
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
        # A budgeted value that could not be measured fails: a card that never shows must
        # not pass as "not measured".
        ok = None if budget is None else (value is not None and value <= budget)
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
    add("Idle: wake-ups per 5 s", idle["wakes_per_5s"], "idle_wakes_per_5s")
    add("Idle: disk writes per minute", idle["writes_per_min"], "writes_per_min")
    add("Idle: processes", idle["procs"], fmt="{:d}")
    notes.append("Idle wake-ups per 5 s by thread: " + "; ".join(idle["threads"]))

    # 3. Counting.
    nudge()
    time.sleep(1)
    takes_input = idle_ms() < 1500
    if not takes_input:
        notes.append("This machine does not take simulated input, so counting and the card were not measured.")
    if takes_input:
        # The first input after a long idle opens a new stretch, which is saved once (one
        # row). Let that happen before measuring: the budget is for steady work, not for it.
        for _ in range(15):
            nudge()
            time.sleep(1)
    counting = sample(app.root, 120, nudge) if takes_input else None
    add("Counting: memory, no window (MB)", mb(tree(app.root)) if takes_input else None, "idle_mb")
    add("Counting: CPU (% of machine)", counting and counting["cpu_pct"], "cpu_pct", "{:.3f}")
    add("Counting: wake-ups per 5 s", counting and counting["wakes_per_5s"], "counting_wakes_per_5s")
    add("Counting: disk writes per minute", counting and counting["writes_per_min"], "writes_per_min")
    if counting:
        notes.append("Counting wake-ups per 5 s by thread: " + "; ".join(counting["threads"]))

    # 4. Card: due 5 minutes after counting started; keep working until it shows.
    card = None
    card_mb = released_mb = release_s = card_writes = None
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
            parts = breakdown(tree(app.root))
            for p in tree(app.root):
                try:
                    cmd = p.cmdline()
                    if "webview" in p.name().lower() and not any(a.startswith("--type=") for a in cmd):
                        flags = [a for a in cmd if a.startswith(("--disable", "--enable", "--no-", "--in-process", "--js-flags", "--renderer"))]
                        notes.append("Browser process switches: `" + " ".join(flags) + "`")
                except (psutil.NoSuchProcess, psutil.AccessDenied):
                    pass
            notes.append("Card memory by process (MB): " + "; ".join(f"{r} {v:.1f}" for r, v in parts))
            shot = os.environ.get("PERF_SCREENSHOT")
            if shot:
                try:
                    from PIL import ImageGrab

                    full = ImageGrab.grab()
                    full.save(shot)
                    # The card sits top-right; its crop goes to the log as base64 so it can
                    # be checked without downloading the artifact.
                    import base64
                    import io

                    w, _ = full.size
                    buf = io.BytesIO()
                    full.crop((w - 480, 0, w, 220)).save(buf, "PNG", optimize=True)
                    print("PERF_CARD_PNG " + base64.b64encode(buf.getvalue()).decode())
                except Exception as e:  # a missing screenshot must not fail the run
                    notes.append(f"No screenshot: {e}")
            # Hands off: the 10 s break runs, then the "Break taken" pill, then the window
            # closes. Memory is read until it is back under the idle budget.
            # The app's own process writes the database; WebView2's processes exit with the
            # window and take their counters with them, so they are left out here.
            w0 = counters([app.root])[2]
            deadline = time.monotonic() + 60
            while time.monotonic() < deadline and not app.closed():
                time.sleep(0.25)
            if app.closed():
                t0 = time.monotonic()
                trace = []
                while time.monotonic() - t0 < 30:
                    procs = tree(app.root)
                    released_mb = mb(procs)
                    if released_mb < BUDGET["idle_mb"]:
                        break
                    # What is still up, each second, in case it is slow to go.
                    if len(trace) < int(time.monotonic() - t0) + 1:
                        trace.append(f"{time.monotonic() - t0:.0f} s: " + ", ".join(
                            f"{r} {v:.1f}" for r, v in breakdown(procs)))
                    time.sleep(0.25)
                release_s = time.monotonic() - t0
                if release_s > 1:
                    notes.append("Still running after the card closed (MB): " + " | ".join(trace))
            else:
                notes.append("The card did not close within a minute.")
            card_writes = counters([app.root])[2] - w0
    add("Card: shown after due (ms)", card and card[0], "card_ms", "{:d}")
    if card:
        notes.append(f"The card window was {'already prepared' if card[1] else 'created on demand'}.")
    add("Card: memory while showing (MB)", card_mb, "card_mb")
    add("Card: memory after it closed (MB)", released_mb, "idle_mb")
    add("Card: released after closing (s)", release_s, "release_s", "{:.1f}")
    add("Card: write operations, break to close", card_writes, fmt="{:.0f}")
    if card_writes == 0:
        notes.append("No write was counted while a break was saved: the write counter may not see SQLite's writes.")
    app.stop()

    add("Network: connections to other computers", len(REMOTE) if READS[0] else None, "remote_connections", "{:d}")
    notes.append(f"The network watcher read the app's sockets {READS[0]} times.")
    for name, ip, port in sorted(REMOTE):
        notes.append(f"Remote connection: {name} to {ip}:{port}")
    args = os.environ.get("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS")
    if args:
        notes.append(f"WebView2 arguments from the environment: `{args}`")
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
