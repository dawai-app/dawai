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
def over(*_): raise Over("stopped: 12 minutes are over, or someone stopped it")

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

def everything():
    from programs import built, run_all
    lld = {"CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER": "/work/quick/linker", "CARGO_TARGET_DIR": "/work/quick/target"}
    NO_RUN = ["cargo", "test", "--quiet", "--locked", "--workspace", "--no-run"]
    if "a" in what:
        say("first build and lint"); timed(NO_RUN); timed(["./checks/quick/rust-lint"])
        timed(["./check", "quick"])
        for crate in ("time", "dawai"):
            with changed(crate):
                check(f"one new function in {crate}")
                check(f"the same again, nothing to build ({crate})")
    if "b" in what:
        p, clock, used = timed(NO_RUN, lld, "lld first"); say(f"everything from nothing with lld: {p.returncode}, {clock:.1f} s, processor {used:.1f} s")
        timed(NO_RUN)
        for crate in ("time", "song", "dawai"):
            for name, env in (("as now", {}), ("with lld", lld)):
                with changed(crate):
                    p, clock, used = timed(NO_RUN, env)
                    say(f"building the tests after a change in {crate}, {name}: {p.returncode}, {clock:.1f} s, processor {used:.1f} s")
    if "e" in what:
        # The same sound with either linker: a recording from each, and every test that compares renders.
        waves = {}
        for name, env in (("now", {}), ("lld", lld)):
            p, clock, _ = timed("cargo run --quiet --locked -p nodes --example hear -- room", env, f"hear {name}")
            made = sorted((Path(env.get("CARGO_TARGET_DIR", "target")) / "hear").glob("*.wav"), key=lambda f: f.stat().st_mtime)
            waves[name] = made[-1].read_bytes() if p.returncode == 0 and made else p.stdout[-400:]
        say("one node's recording is the same with both:", waves["now"] == waves["lld"], len(waves["now"]))
        os.environ.update(lld)
        s = time.monotonic(); went = run_all(built(), 3)
        say(f"all tests linked with lld pass, sample-for-sample ones among them: {sum(e.count('passed') for e in went)} passed, {time.monotonic() - s:.1f} s")
        for name in lld: os.environ.pop(name)
    if "c" in what or "d" in what:
        programs = built()
    if "c" in what:
        tests, rows = [], []
        for each in programs:
            env = {**each.env, "RUSTC_BOOTSTRAP": "1"}
            r0 = os.times(); s = time.monotonic()
            said = subprocess.run([*each.start, "-Z", "unstable-options", "--report-time"], cwd=each.folder, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace").stdout
            r1 = os.times()
            rows.append((time.monotonic() - s, r1.children_user + r1.children_system - r0.children_user - r0.children_system, each.name, os.path.getsize(each.start[0]) // 1_000_000))
            tests += [(float(t), each.name, name) for name, t in re.findall(r"^test (\S+)(?: - should panic)? \.\.\. ok <([\d.]+)s>", said, re.M)]
        say(f"{len(rows)} programs one after another: {sum(r[0] for r in rows):.1f} s by the clock, {sum(r[1] for r in rows):.1f} s of processor; {len(tests)} tests timed; {sum(r[3] for r in rows)} MB")
        for r in sorted(rows, reverse=True)[:25]: print(f"  {r[0]:5.1f} s  processor {r[1]:5.1f} s  {r[3]:4} MB  {r[2]}")
        tests.sort(reverse=True)
        for t in tests[:45]: print(f"  {t[0]:5.2f} s  {t[1]}  {t[2]}")
        (OUT / "tests.json").write_text(json.dumps([rows, tests]))
    if "d" in what:
        p, clock, used = timed("cargo test --quiet --locked --workspace --doc"); say(f"the examples in the words alone: {clock:.1f} s, processor {used:.1f} s")
        for at_once in (3, 4, 6):
            s = time.monotonic(); went = run_all(programs, at_once)
            say(f"{at_once} at once: {time.monotonic() - s:.1f} s, processor {sum(e.processor for e in went):.1f} s")

free = shutil.disk_usage("/work").free / 1e9
if free < 15: sys.exit(f"Only {free:.0f} GB free: not started.")
signal.signal(signal.SIGALRM, over); signal.signal(signal.SIGTERM, over); signal.alarm(12 * 60)
try:
    everything(); say("done")
except BaseException as why:
    say("ENDED EARLY:", type(why).__name__, why)
finally:
    signal.alarm(0); signal.signal(signal.SIGTERM, signal.SIG_IGN)
    stop_what_runs()
    for folder in FOLDERS: shutil.rmtree(folder, ignore_errors=True)
    print("left in the working copy:", subprocess.check_output(["git", "status", "--short"], text=True) or "nothing", [f.exists() for f in FOLDERS])
