"""Runs the builds in turns, so many rounds, and says what each takes as a share of the first. Each start lies elsewhere in memory."""
import os, statistics, subprocess, sys
rounds, word, program, *trees = sys.argv[1:]
took = {}
for n in range(int(rounds)):
    for k in range(len(trees)):
        tree = trees[(k + n) % len(trees)]
        env = {**os.environ, "PAD": "x" * (n * 272 + 1)}
        said = subprocess.run([f"bin/{tree}-{program}", word], env=env, stdout=subprocess.PIPE, text=True, check=True).stdout
        for line in said.splitlines():
            name, x = line.split("\t")
            took.setdefault(name, {}).setdefault(tree, []).append(float(x))
print(f"name | {trees[0]} middle | " + " | ".join(f"{t}: middle %, fastest %, quarter %" for t in trees[1:]))
for name, by in took.items():
    first = by[trees[0]]
    def more(f, t): return (f(by[t]) / f(first) - 1) * 100
    quarter = lambda v: sorted(v)[len(v) // 4]
    print(f"{name} | {statistics.median(first):.1f} ({min(first):.1f}..{max(first):.1f}) | " + " | ".join(
        f"{t}: {more(statistics.median, t):+.1f} {more(min, t):+.1f} {more(quarter, t):+.1f}{' OVER' if more(statistics.median, t) > 3 else ''}" for t in trees[1:]))
