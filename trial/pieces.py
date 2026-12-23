"""Runs pieces of the crash trial (#341), two side by side, and says how each went as soon as it's there.
A piece is `19 crash` or `20 disk`: a song's number and one of the two tests. For #513 only, never for main."""
import json, os, re, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor

TESTS = {"crash": "a_crash_anywhere_leaves_the_song_whole", "disk": "a_disk_that_fails_loses_nothing"}
begin = time.monotonic()
built = subprocess.run(["cargo", "test", "--locked", "--release", "-p", "song", "--test", "saving", "--no-run", "--message-format=json"], stdout=subprocess.PIPE, text=True, check=True).stdout
found = [m["executable"] for m in map(json.loads, built.splitlines()) if m.get("executable") and m["target"]["name"] == "saving"]
assert len(found) == 1, found
print(f"BUILT in {time.monotonic() - begin:.0f} s", flush=True)


def piece(what):
    seed, test = what.split()
    env = dict(os.environ, SAVING_SEED=seed, SAVING_SESSIONS="1", SAVING_EVERY="1")
    if int(seed) % 4 > 1:  # it begins with a song that was made before, so every byte would take hours
        env |= {"SAVING_EVERY": "97", "SAVING_ENDS": "1"}
    since = time.monotonic()
    ran = subprocess.run([found[0], "--exact", TESTS[test], "--nocapture"], cwd="crates/song", env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
    crashes = re.search(r"^(\d+) crashes,.*$", ran.stdout, re.M)
    good = ran.returncode == 0 and "1 passed" in ran.stdout and crashes and int(crashes[1]) > 0
    print(f"{'PASSED' if good else 'FAILED'} {what}, {time.monotonic() - since:.0f} s, exit {ran.returncode}: {crashes[0] if crashes else 'no count'}", flush=True)
    if not good:
        print(ran.stdout, flush=True)
    return good


pieces = [p.strip() for p in sys.argv[1].split(",")]
assert all(re.fullmatch(r"\d+ (crash|disk)", p) for p in pieces), pieces
with ThreadPoolExecutor(2) as two:
    went = list(two.map(piece, pieces))
print(f"{sum(went)} of {len(went)} passed")
sys.exit(not all(went))
