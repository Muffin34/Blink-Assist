#!/usr/bin/env python3
"""Makes src-tauri/sounds/caught.wav: Specs' little "uh-oh" when a strict break starts over.

Two soft falling notes, like a small sigh: mono, 32 kHz, 16-bit, peak -1 dBFS, the same as
the other cues (scripts/make_sounds.sh). Synthesized here, so it needs no source file.
Usage: python3 scripts/make_hmph.py
"""
import math
import struct
import wave
from pathlib import Path

RATE = 32_000
PEAK = 10 ** (-1 / 20)


def note(freq_from: float, freq_to: float, secs: float) -> list[float]:
    n = int(RATE * secs)
    out, phase = [], 0.0
    for i in range(n):
        t = i / n
        f = freq_from + (freq_to - freq_from) * t
        # A touch of vibrato makes it sound voiced rather than electronic.
        f *= 1 + 0.012 * math.sin(2 * math.pi * 7 * i / RATE)
        phase += 2 * math.pi * f / RATE
        # Fundamental plus a soft second and third harmonic: a rounded, cartoon voice.
        v = math.sin(phase) + 0.35 * math.sin(2 * phase) + 0.12 * math.sin(3 * phase)
        attack = min(1.0, i / (0.012 * RATE))
        release = min(1.0, (n - i) / (0.05 * RATE))
        out.append(v * attack * release)
    return out


samples = note(620, 600, 0.12) + [0.0] * int(0.035 * RATE) + note(470, 400, 0.2)
top = max(abs(s) for s in samples)
pcm = b"".join(struct.pack("<h", round(s / top * PEAK * 32767)) for s in samples)
out = Path(__file__).resolve().parent.parent / "src-tauri" / "sounds" / "caught.wav"
with wave.open(str(out), "wb") as w:
    w.setnchannels(1)
    w.setsampwidth(2)
    w.setframerate(RATE)
    w.writeframes(pcm)
print(f"{out.name}: {out.stat().st_size} bytes")
