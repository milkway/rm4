#!/usr/bin/env python3
"""Expand every ```m4 block of the skill with the real rm4 and compare the result with
the ```output block that follows it, byte for byte.

    python3 .github/scripts/check_skill_snippets.py

An ```m4 block with no ```output block after it only has to expand without an
error. A fence marked `skip` is left alone; `-P` and other single flags after the
language are passed to rm4 (```m4 -P). Set RM4 to try another binary (RM4=m4 checks
the examples against GNU m4).
"""
import os, pathlib, re, subprocess, sys

here = pathlib.Path(__file__).resolve().parents[2] / "skills" / "rm4"
docs = [here / "SKILL.md"] + sorted((here / "references").glob("*.md"))
fence = re.compile(r"^```(m4|output)([^\n]*)\n(.*?)^```[ \t]*$", re.M | re.S)
rm4 = os.environ.get("RM4", "rm4")

ok = bad = 0
for doc in docs:
    blocks = list(fence.finditer(doc.read_text()))
    for i, m in enumerate(blocks):
        if m.group(1) != "m4":
            continue
        opts = m.group(2).split()
        if "skip" in opts:
            continue
        name = f"{doc.stem}:{doc.read_text()[:m.start()].count(chr(10)) + 1}"
        r = subprocess.run([rm4, *[o for o in opts if o.startswith("-")], "-"],
                           input=m.group(3), capture_output=True, text=True, cwd=here)
        if r.returncode != 0 or r.stderr:
            bad += 1; print(f"FAIL {name}: {r.stderr.strip() or 'exit ' + str(r.returncode)}"); continue
        nxt = blocks[i + 1] if i + 1 < len(blocks) else None
        if nxt and nxt.group(1) == "output" and r.stdout != nxt.group(3):
            bad += 1
            print(f"FAIL {name}: output differs\n--- expected\n{nxt.group(3)}--- got\n{r.stdout}---")
            continue
        ok += 1
print(f"{ok} ok, {bad} failed")
sys.exit(1 if bad else 0)
