"""Plants one fault at a time in a worktree, runs the node's own tests and the shared rules, puts it back. plant.py <worktree> [n ...]
plant.py <worktree> look: only says whether each old text is there once, and builds nothing. Written at 52b2752."""
import os, subprocess, sys, time
from pathlib import Path
W = Path(sys.argv[1]); N = "crates/nodes/src/all/free_lfo.rs"; ALL = ["-p", "nodes", "--lib", "--", "free_lfo::", "every_node::", "--include-ignored"]
F = {
1: (N, "BLOCK as f64 / f64::from(rate.0),", "BLOCK as f64 / 48_000.0,"),
2: (N, "        if io.jumped {", "        if false && io.jumped {"),
3: (N, "if self.in_box && io.started.0[v] {", "if io.started.0[v] {"),
4: (N, "if self.in_box && io.started.0[v] {", "if false && io.started.0[v] {"),
5: (N, "* io.note.since[v];", "* io.note.since[0];"),
6: (N, "if self.in_box && io.started.0[v] {", "if self.in_box && io.started.0[0] {"),
7: (N, "            if which.0[v] {", "            if which.any() {"),
8: (N, "                self.at[v] = 0.0;\n            }\n        }\n    }\n}", "            }\n        }\n    }\n}"),
9: (N, "self.at[v] + f64::from(speed.0[v]) * self.block;", "self.at[v] + f64::from(speed.0[0]) * self.block;"),
10: (N, "self.at[v] = at - at.floor();", "self.at[v] = f64::from((at - at.floor()) as f32);"),
11: (N, "self.at[v] + f64::from(speed.0[v]) * self.block;", "self.at[v] + f64::from(speed.0[v]) * f64::from(io.beats) / 2.0;"),
12: (N, "set.start.end() / 100.0).fract()", "set.start.end() / 90.0).fract()"),
13: (N, "(x + 0.25).fract()", "(x + 0.75).fract()"),
14: (N, "Shape::Saw => x * 2.0 - 1.0", "Shape::Saw => 1.0 - x * 2.0"),
15: (N, "x.below(0.5).pick(Wide::ONE, -Wide::ONE)", "x.below(0.5).pick(-Wide::ONE, Wide::ONE)"),
16: (N, "shape * set.depth.end() / 100.0", "shape * (set.depth.end() / 100.0) * (set.depth.end() / 100.0)"),
}
for n in [int(x) for x in sys.argv[2:] if x != "look"] or F:
    f, a, b = F[n]; p = W/f; old = p.read_text(); there = old.count(a)
    if there != 1 or "look" in sys.argv: print(n, "there" if there == 1 else f"THERE {there} TIMES: write it again"); continue
    p.write_text(old.replace(a, b)); s = time.time()
    try: r = subprocess.run(["cargo", "test", "--locked", *ALL], cwd=W, capture_output=True, text=True, env={**os.environ, "CARGO_INCREMENTAL": "0", "CARGO_BUILD_JOBS": "3"})
    finally: p.write_text(old)
    out = r.stdout + r.stderr; bad = [l for l in out.splitlines() if l.startswith("test ") and l.endswith("FAILED")]
    print(n, "noticed" if bad else "COMPILE?" if r.returncode else "NOT NOTICED", f"{time.time() - s:.0f} s", bad[:4] or (out[-300:] if r.returncode else ""), flush=True)
