#!/usr/bin/env python3
"""Time rm4 against GNU m4 on the circuit_macros examples (pgf output).

    tools/bench-circuit-macros.py <circuit_macros dir> <gnu m4> <rm4>

Best of five runs per file and program; prints the totals and the files
where rm4 does worst.
"""
import glob
import os
import subprocess
import sys
import time

cm, gnu, rm4 = sys.argv[1:4]
os.chdir(os.path.join(cm, "examples"))
rows = []
for f in sorted(glob.glob("*.m4")):
    t = []
    for prog in (gnu, rm4):
        best = float("inf")
        for _ in range(5):
            t0 = time.perf_counter()
            subprocess.run([prog, "-I", cm, "pgf.m4", f], capture_output=True)
            best = min(best, time.perf_counter() - t0)
        t.append(best * 1000)
    rows.append((t[1] / t[0], f, t[0], t[1]))
g = sum(r[2] for r in rows)
r4 = sum(r[3] for r in rows)
print(f"{len(rows)} files: GNU m4 {g:.0f} ms, rm4 {r4:.0f} ms, ratio {r4 / g:.2f}")
print(f"rm4 is faster in {sum(r[0] < 1 for r in rows)} of {len(rows)}")
for r in sorted(rows, reverse=True)[:5]:
    print("  %.2fx %-22s GNU %.1f ms  rm4 %.1f ms" % r)
