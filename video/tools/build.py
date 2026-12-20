#!/usr/bin/env python3
"""Writes the scene files from scenes/*.html, putting Specs' drawings (from src/lib/specs.ts,
made by tools/specs.ts) where a scene says {{specs:name:id}}. Run after changing a scene."""
import json, re, subprocess, sys
from pathlib import Path

here = Path(__file__).resolve().parent.parent
svgs = json.loads(subprocess.check_output(
    ["node", "--experimental-strip-types", str(here / "tools/specs.ts")], stderr=subprocess.DEVNULL))

def specs(m):
    name, el_id = m.group(1), m.group(2)
    return svgs[name].replace("<svg ", f'<svg id="{el_id}" ', 1)

for src in sorted((here / "scenes").glob("*.html")):
    out = re.sub(r"\{\{specs:(\w+):([\w-]+)\}\}", specs, src.read_text())
    (here / "compositions" / src.name).write_text(out)
    print("wrote compositions/" + src.name)
