"""Where ./check quick's time goes (#452). Runs alone on the Mac, in /work/hub. Puts back what it changes.
measure.py [a] [b] [c] [d]: the check by itself, building by either linker, each test, and three against more at once."""
import json, os, re, shutil, signal, subprocess, sys, time
from pathlib import Path
os.chdir("/work/hub")
OUT = Path("/work/quick/out"); OUT.mkdir(exist_ok=True)
sys.path.insert(0, "checks"); sys.dont_write_bytecode = True
what = sys.argv[1:] or list("abcde")
LINES = {"time": "crates/time/src/lib.rs", "song": "crates/song/src/lib.rs", "dawai": "crates/dawai/src/main.rs"}
began = time.monotonic()

def say(*words): print(f"[{time.monotonic() - began:5.0f}]", *words, flush=True)

def timed(command, env=None, name=None):
    r0 = os.times(); s = time.monotonic()
    p = subprocess.run(command, shell=isinstance(command, str), env={**os.environ, **(env or {})}, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
    r1 = os.times()
    if name: (OUT / f"{name}.txt").write_text(p.stdout)
    return p, time.monotonic() - s, r1.children_user + r1.children_system - r0.children_user - r0.children_system

FOLDERS = [Path("/work/hub/target"), Path("/work/quick/target")]

def stop_what_runs():
    """Whatever was started from either folder, or works in it."""
    for each in Path("/proc").iterdir():
        if not each.name.isdigit() or int(each.name) in (os.getpid(), os.getppid()): continue
        try: places = [os.readlink(each / "exe"), os.readlink(each / "cwd")]
        except OSError: continue
        if any(place.startswith(("/work/hub", "/work/quick/target")) for place in places):
            try: os.kill(int(each.name), signal.SIGKILL)
            except ProcessLookupError: pass

class Over(Exception): pass
def over(*_): raise Over("stopped: 9 minutes are over, or someone stopped it")

class changed:
    """A new function that nothing uses but is public, as if someone had worked on it."""
    n = 0
    def __init__(self, crate): self.file = Path(LINES[crate])
    def __enter__(self):
        changed.n += 1
        self.was = self.file.read_bytes()
        self.file.write_bytes(self.was + f"\n#[doc(hidden)]\n#[allow(dead_code)]\npub fn planted_{changed.n}() -> u32 {{\n    {changed.n}\n}}\n".encode())
    def __exit__(self, *_): self.file.write_bytes(self.was)

def check(name):
    p, clock, used = timed(["./check", "quick"], name=name)
    say(f"== {name}: {clock:.1f} s, processor {used:.1f} s")
    print("\n".join(l for l in p.stdout.splitlines() if re.match(r"(passed|failed|too slow) .*[1-9]\.\d s|    Note|PASSED|FAILED|On a busy", l)), flush=True)

class Memory:
    """The most that programs from these folders held at one moment, shared parts counted once."""
    def __enter__(self):
        import threading
        self.most, self.on = 0, True
        def look():
            while self.on:
                now = 0
                for each in Path("/proc").iterdir():
                    if not each.name.isdigit(): continue
                    try:
                        if "/target/" not in os.readlink(each / "exe"): continue
                        now += int(re.search(r"^Pss:\s+(\d+)", (each / "smaps_rollup").read_text(), re.M)[1])
                    except (OSError, TypeError): pass
                self.most = max(self.most, now)
                time.sleep(0.05)
        self.thread = threading.Thread(target=look); self.thread.start(); return self
    def __exit__(self, *_): self.on = False; self.thread.join()

NODE = "crates/nodes/src/all/drive.rs"
LINES["kit"] = "crates/kit/src/lib.rs"; LINES["engine"] = "crates/engine/src/lib.rs"

def everything():
    from programs import built, run_all
    NO_RUN = ["cargo", "test", "--quiet", "--locked", "--workspace", "--no-run"]
    toml = Path("Cargo.toml"); was = toml.read_text()
    def levels(kit_nodes, engine):
        text = was
        for crate, level in (("kit", kit_nodes), ("nodes", kit_nodes), ("engine", engine)):
            old = f"[profile.dev.package.{crate}]\nopt-level = 1\n"; assert text.count(old) == 1
            text = text.replace(old, old.replace("1", str(level)))
        toml.write_text(text)
    try:
        for level in (1, 2, 3):
            levels(level, level)
            p, clock, used = timed(NO_RUN); say(f"level {level}: everything after this change of level {'(from nothing)' if level == 1 else ''}: exit {p.returncode}, {clock:.1f} s, processor {used:.1f} s")
            programs = built()
            s = time.monotonic(); went = run_all(programs, 5)
            say(f"level {level}: all tests {time.monotonic() - s:.1f} s, processor {sum(e.processor for e in went):.1f} s, {sum(e.count('passed') for e in went)} passed")
            for e in sorted(went, key=lambda e: -e.processor)[:9]: print(f"      {e.processor:5.1f} s  {e.name}")
            if level == 1:
                p = next(e for e in programs if e.name == "dawai, tests/together.rs")
                went = subprocess.run([*p.start, "-Z", "unstable-options", "--report-time", "--test-threads=1"], cwd=p.folder, env={**p.env, "RUSTC_BOOTSTRAP": "1"}, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
                print("\n".join(l for l in went.stdout.splitlines() if "<" in l), flush=True)
            for crate in ("kit", "engine"):
                with changed(crate):
                    p, clock, used = timed(NO_RUN); say(f"level {level}: building after a change in {crate}: exit {p.returncode}, {clock:.1f} s, processor {used:.1f} s")
            file = Path(NODE); node = file.read_text()
            try:
                file.write_text(node + "\n// A change.\nconst _PLANTED: u32 = 1;\n")
                p, clock, used = timed(NO_RUN); say(f"level {level}: building after a change in one node: exit {p.returncode}, {clock:.1f} s, processor {used:.1f} s")
            finally: file.write_text(node)
    finally: toml.write_text(was)
    file = Path(NODE); node = file.read_text()
    timed(NO_RUN); timed(["checks/quick/rust-lint"])
    try:
        file.write_text(node + "\n// A change.\n")
        p, clock, used = timed(["checks/quick/rust-test"], {"CHANGED_FILES": NODE}, "one node")
        say(f"rust-test after a change in one node, at the levels of now: exit {p.returncode}, {clock:.1f} s, processor {used:.1f} s"); print("\n".join(p.stdout.splitlines()[-4:]), flush=True)
    finally: file.write_text(node)

free = shutil.disk_usage("/work").free / 1e9
if free < 20: sys.exit(f"Only {free:.0f} GB free: not started.")
signal.signal(signal.SIGALRM, over); signal.signal(signal.SIGTERM, over); signal.alarm(9 * 60)
try:
    everything(); say("done")
except BaseException as why:
    say("ENDED EARLY:", type(why).__name__, why)
finally:
    signal.alarm(0); signal.signal(signal.SIGTERM, signal.SIG_IGN)
    stop_what_runs()
    for folder in FOLDERS: shutil.rmtree(folder, ignore_errors=True)
    print("left in the working copy:", subprocess.check_output(["git", "status", "--short"], text=True) or "nothing", [f.exists() for f in FOLDERS])
