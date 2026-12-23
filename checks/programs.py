"""Builds the Rust test programs with cargo, and runs them side by side. For checks/quick/rust-test and checks/full/tests-in-full.

cargo itself runs one after another, and most of them wait for one slow test.
"""
import json, os, re, signal, subprocess, sys, threading
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path

# These run after the others, one at a time. A whole crate, or one program of it.
ALONE = {
    "players": "a player is stopped by how much processor time it uses, and that grows on a busy computer",
    "dawai, tests/runs_players.rs": "it runs players too",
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
    p = subprocess.Popen([*program.start, *words], cwd=program.folder, env=program.env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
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
    return Went(program.name, said, why, used.ru_utime + used.ru_stime)


def most(went):
    """The programs that took most processor time, so that growth is seen."""
    most = sorted(went, key=lambda each: -each.processor)[:5]
    return f"Note: most processor time: {'; '.join(f'{each.name} {each.processor:.1f} s' for each in most)}."


def run_all(programs, at_once, *words):
    """Runs them all, also when one fails. Then it ends the check if any did, and shows everything that those said."""
    together = [program for program in programs if not program.is_alone()]
    with ThreadPoolExecutor(at_once) as side_by_side:
        went = list(side_by_side.map(lambda program: run(program, words), together))
    went += [run(program, words) for program in programs if program.is_alone()]
    if failed := [each for each in went if each.why]:
        print(*[f"{each.name}:\n{each.said}" for each in failed], sep="\n", flush=True)
        sys.exit("\n".join(f"{each.name} {each.why}." for each in failed))
    return went
