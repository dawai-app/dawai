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
def over(*_): raise Over("stopped: 8 minutes are over, or someone stopped it")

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

FAULT = ("crates/stage/src/performing.rs", "let since = self.now().running;", "let since = Ticks(self.now().running.0 - 1);")

def everything():
    from programs import built, run_all
    beside = {"CARGO_TARGET_DIR": "/work/quick/target"}
    NO_RUN = ["cargo", "test", "--quiet", "--locked", "--workspace", "--no-run"]
    say("first check, builds all"); check("first")
    file = Path("checks/quick/rust-test"); was = file.read_text(); line = re.search(r"^AT_ONCE = .*$", was, re.M)[0]
    try:
        for at_once in (3, 4, 5):
            file.write_text(was.replace(line, f"AT_ONCE = {at_once}"))
            with changed("time"), Memory() as memory: check(f"one new function in time, {at_once} at once")
            say(f"{at_once} at once: our own programs held at most {memory.most / 1024:.0f} MB at one moment")
    finally: file.write_text(was)
    with changed("dawai"): check("one new function in dawai")
    programs = built()
    p, clock, used = timed(["checks/full/tests-in-full"], name="long"); say(f"tests-in-full: exit {p.returncode}, {clock:.1f} s"); print("\n".join(p.stdout.splitlines()[-6:]), flush=True)
    p = next(e for e in programs if e.name == "dawai, tests/launches.rs")
    went = subprocess.run([*p.start, "--ignored", "in_full"], cwd=p.folder, env=p.env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True); say("launches, long:", [l for l in went.stdout.splitlines() if "in_full" in l])
    p, clock, used = timed(["checks/full/nodes-are-found"], name="found"); say(f"nodes-are-found: exit {p.returncode}, {clock:.1f} s"); print("\n".join(p.stdout.splitlines()[-6:]), flush=True)
    other = subprocess.Popen(NO_RUN, env={**os.environ, **beside}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    with changed("dawai"): check("one new function in dawai, with another build from nothing beside it")
    say("the other build is still going:", other.poll() is None); other.wait()
    fault = Path(FAULT[0]); was = fault.read_text(); assert was.count(FAULT[1]) == 1
    try:
        fault.write_text(was.replace(FAULT[1], FAULT[2]))
        p, clock, used = timed("cargo test --quiet --locked --workspace --test launches")
        say("planted fault, launches fail:", re.findall(r"^test (\S+) \.\.\. FAILED|^    (\S+)$", p.stdout, re.M)[:8], p.returncode)
    finally: fault.write_text(was)

free = shutil.disk_usage("/work").free / 1e9
if free < 20: sys.exit(f"Only {free:.0f} GB free: not started.")
signal.signal(signal.SIGALRM, over); signal.signal(signal.SIGTERM, over); signal.alarm(8 * 60)
try:
    everything(); say("done")
except BaseException as why:
    say("ENDED EARLY:", type(why).__name__, why)
finally:
    signal.alarm(0); signal.signal(signal.SIGTERM, signal.SIG_IGN)
    stop_what_runs()
    for folder in FOLDERS: shutil.rmtree(folder, ignore_errors=True)
    print("left in the working copy:", subprocess.check_output(["git", "status", "--short"], text=True) or "nothing", [f.exists() for f in FOLDERS])
