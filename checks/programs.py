"""Builds the Rust test programs with cargo, and runs them side by side. For the checks that run Rust tests.

cargo itself runs one after another, and most of them wait for one slow test.
"""
import json, os, re, signal, subprocess, sys, threading, time
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path

# These run after the others, one at a time. A whole crate, or one program of it.
ALONE = {
    "players": "a player is stopped by how much processor time it uses, and that grows on a busy computer",
    "dawai, tests/runs_players.rs": "it runs players too",
}

# These take longest, so they start first. When one of them comes last, everything has to wait for it. If this isn't true any
# more, nothing is missed and it only takes longer: `most` says which took longest.
FIRST = [
    "measure, tests/hits.rs",
    "song, tests/saving.rs",
    "dawai, tests/together.rs",
    "engine, tests/random_settings.rs",
    "song, tests/sessions.rs",
    "stage, tests/sessions.rs",
    "nodes, src/lib.rs",
    "dawai, tests/hear.rs",
    "dawai, tests/launches.rs",
    "dawai, tests/speakers.rs",
]

# On Linux dawai's long work gives way by its nice value: see crates/system/src/gives_way.rs. Beside other test programs it would get a
# tenth of what they do, and no time limit in a test is meant for that. So they're all as nice as that work from the start, but for
# these. What's lost: in these checks the work that gives way isn't lower than the rest, so none of them sees that the rest goes first.
NICE = ["nice", "-n", "10"] if sys.platform == "linux" else []
NOT_NICE = {
    "system, tests/gives_way.rs": "it tests that a thread gets nicer, so it has to begin as dawai does",
}

# After so many seconds a program is named while it still runs. ./check stops a step that takes too long, and then shows this.
LONG = 15


@dataclass
class Program:
    name: str
    crate: str
    folder: Path
    main: Path
    """The file it's made from."""
    start: list
    env: dict

    def is_alone(self):
        return self.crate in ALONE or self.name in ALONE


@dataclass
class Went:
    name: str
    said: str
    why: str
    """What went wrong, if anything did."""
    processor: float
    took: float
    """By the clock."""

    def count(self, what):
        return sum(int(n) for n in re.findall(rf"^test result: ok\..* (\d+) {what}", self.said, re.M))


def built(*which):
    """Every test program, built just now if it had to be. `which` is for cargo."""
    command = ["cargo", "test", "--locked", "--workspace", *which, "--no-run", "--message-format=json-render-diagnostics"]
    went = subprocess.run(command, stdout=subprocess.PIPE, text=True)
    if went.returncode:
        sys.exit(went.returncode)
    programs = []
    for made in map(json.loads, filter(None, went.stdout.splitlines())):
        if made["reason"] != "compiler-artifact" or not made["executable"] or not made["profile"]["test"]:
            continue
        folder, main = Path(made["manifest_path"]).resolve().parent, Path(made["target"]["src_path"]).resolve()
        crate = re.search(r'^name *= *"(.+?)"', (folder / "Cargo.toml").read_text(), re.M)[1]
        # cargo tells a test program which crate it's of, and starts it in that crate's folder.
        env = {**os.environ, "CARGO_MANIFEST_DIR": str(folder), "CARGO_PKG_NAME": crate}
        programs.append(Program(f"{crate}, {main.relative_to(folder)}", crate, folder, main, [made["executable"]], env))
    return programs


def run(program, words):
    since = time.monotonic()
    nice = [] if program.name in NOT_NICE else NICE
    p = subprocess.Popen([*nice, *program.start, *words], cwd=program.folder, env=program.env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
    slow = threading.Timer(LONG, print, [f"{program.name} is still running after {LONG} s."], {"flush": True})
    slow.start()
    said = p.stdout.read()
    slow.cancel()
    _, status, used = os.wait4(p.pid, 0)
    p.returncode = code = os.waitstatus_to_exitcode(status)
    if code < 0:  # a crash, or no memory left
        why = f"was stopped by {signal.Signals(-code).name}"
    elif code:
        why = f"ended with {code}"
    else:
        # One that ends by itself halfway says nothing about it.
        why = "" if "test result: ok." in said else "ended before its tests were done"
    return Went(program.name, said, why, used.ru_utime + used.ru_stime, time.monotonic() - since)


def most(went):
    """The programs that took most processor time and longest by the clock, so that growth is seen."""
    said = []
    for what, much in (("most processor time", lambda each: each.processor), ("longest by the clock", lambda each: each.took)):
        some = sorted(went, key=much, reverse=True)[:6]
        said.append(f"Note: {what}: {'; '.join(f'{each.name} {much(each):.1f} s' for each in some)}.")
    return "\n".join(said)


def run_all(programs, at_once, *words):
    """Runs them all, also when one fails. Then it ends the check if any did, and shows everything that those said."""
    together = [program for program in programs if not program.is_alone()]
    # Before them all what's cargo's own, which still has to build something.
    together.sort(key=lambda program: -1 if not program.crate else FIRST.index(program.name) if program.name in FIRST else len(FIRST))
    with ThreadPoolExecutor(at_once) as side_by_side:
        went = list(side_by_side.map(lambda program: run(program, words), together))
    went += [run(program, words) for program in programs if program.is_alone()]
    if failed := [each for each in went if each.why]:
        print(*[f"{each.name}:\n{each.said}" for each in failed], sep="\n", flush=True)
        sys.exit("\n".join(f"{each.name} {each.why}." for each in failed))
    return went
