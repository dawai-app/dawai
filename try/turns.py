"""Runs the builds in turns, so many rounds, and says what each takes as a share of the first, for each of the three ways of
building and for the three together. Each start lies elsewhere in memory."""
import os, statistics, subprocess, sys
rounds, word, program, *trees = sys.argv[1:]
builds = [(t, w) for w in "012" for t in trees]
took = {}
for n in range(int(rounds)):
    for k in range(len(builds)):
        build = builds[(k + n * 2) % len(builds)]
        env = {**os.environ, "PAD": "x" * (n * 272 + 1)}
        said = subprocess.run([f"bin/{build[0]}{build[1]}-{program}", word], env=env, stdout=subprocess.PIPE, text=True, check=True).stdout
        for line in said.splitlines():
            name, x = line.split("\t")
            took.setdefault(name, {}).setdefault(build, []).append(float(x))
for name, by in took.items():
    mid = {b: statistics.median(v) for b, v in by.items()}
    first = [mid[trees[0], w] for w in "012"]
    said = [f"{name} | {first[0]:.1f} {first[1]:.1f} {first[2]:.1f}"]
    for t in trees[1:]:
        now = [mid[t, w] for w in "012"]
        each = " ".join(f"{(b / a - 1) * 100:+.1f}" for a, b in zip(first, now))
        all3 = (sum(now) / sum(first) - 1) * 100
        said.append(f"{t}: {all3:+.1f} ({each}){' OVER' if all3 > 3 else ''}")
    print(" | ".join(said), flush=True)
