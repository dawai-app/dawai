"""Songs 41 to 48 of the crash tests at every byte, in 40 parts each (#513, for builder-34). Two side by side, each line as
soon as it's there. For #513 only, never for main.

  parts.py 1 2 3      these parts of all 16 runs, part by part
  parts.py whole      first: that the parts of song 1 add up to the whole
"""
import json, os, re, subprocess, sys, threading, time
from concurrent.futures import ThreadPoolExecutor

TESTS = {"crash": "a_crash_anywhere_leaves_the_song_whole", "disk": "a_disk_that_fails_loses_nothing"}
built = subprocess.run(["cargo", "test", "--locked", "--release", "-p", "song", "--test", "saving", "--no-run", "--message-format=json"], stdout=subprocess.PIPE, text=True, check=True).stdout
found = [m["executable"] for m in map(json.loads, built.splitlines()) if m.get("executable") and m["target"]["name"] == "saving"]
assert len(found) == 1, found
failed, stop, took = set(), threading.Lock(), {}


def one(song, test, part, parts, made=True):
    """How many crashes, or None if it went wrong."""
    if (song, test) in failed:
        return None
    env = dict(os.environ, SAVING_SEED=str(song), SAVING_SESSIONS="1", SAVING_EVERY="1", SAVING_PARTS=str(parts), SAVING_PART=str(part))
    if made:
        env["SAVING_MADE"] = "1"
    since = time.monotonic()
    ran = subprocess.run([found[0], "--exact", "--nocapture", TESTS[test]], cwd="crates/song", env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
    line = re.search(r"^(\d+) crashes, \d+ left out, and failed: .*$", ran.stdout, re.M)
    good = ran.returncode == 0 and "1 passed" in ran.stdout and line and int(line[1]) > 0
    seconds = time.monotonic() - since
    with stop:
        print(f"{'PASSED' if good else 'FAILED'} song {song} {test} part {part} of {parts}, {seconds:.0f} s, exit {ran.returncode}: {line[0] if line else 'no count'}", flush=True)
        took[song, test] = took.get((song, test), 0) + seconds
        if not good:
            failed.add((song, test))
            print(ran.stdout, flush=True)
    return int(line[1]) if good else None


with ThreadPoolExecutor(2) as two:
    if sys.argv[1] == "whole":
        ways = [(1, "crash", part, 4, False) for part in range(4)] + [(1, "crash", 0, 1, False)]
        *parts, whole = two.map(lambda way: one(*way), ways)
        same = None not in [*parts, whole] and sum(parts) == whole
        print(f"The parts add up to {parts}, the whole is {whole}: {'the same' if same else 'NOT the same'}", flush=True)
        if not same:
            sys.exit(1)
    for part in map(int, sys.argv[2:] if sys.argv[1] == "whole" else sys.argv[1:]):
        list(two.map(lambda run: one(*run, part, 40), [(song, test) for test in TESTS for song in range(41, 49)]))
print("Seconds of one processor:", ", ".join(f"{song} {test} {seconds:.0f}" for (song, test), seconds in took.items()), "in all", round(sum(took.values())))
sys.exit(bool(failed))
