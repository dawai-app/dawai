"""Plants one fault at a time and says whether the tests notice. `plant.py <repository> --look` only checks that each fits."""
import subprocess, sys, time
from pathlib import Path

root, look = Path(sys.argv[1]), "--look" in sys.argv
SONG = "cargo test --quiet --locked -p song --test words --test valid --test examples --test sessions --test zz_trial_425".split()
LINK = "cargo test --quiet --locked -p link".split()
DAWAI = "cargo test --quiet --locked -p dawai --test window".split()
S, P, L = "crates/song/src/song.rs", "crates/song/src/places.rs", "crates/link/src/"
FAULTS = [
    ("together without last_changed", S, "if self.history.last_changed(*id, *field) != change.number {", "if false {", [SONG, LINK]),
    ("together counts undone steps", S, "**n <= change.number && self.undone_by(**n).is_none()", "**n <= change.number", [SONG]),
    ("an unset value isn't its start", S, "(from != to).then(", "(was != last).then(", [SONG]),
    ("words from the whole group", S, "targets.iter().filter(|n| self.undone_by(**n).is_none())", "targets.iter().filter(|_| true)", [SONG]),
    ("a title of its own is ignored", S, "all.len() > 1 && all.iter().all(|c| c.by.title.is_none())", "all.len() > 1", [SONG]),
    ("any field will do", S, "if (of, its) == (id, field) => last = now", "if of == id && its.to_string() != \"\" => last = now", [SONG]),
    ("tap left out", P, "(from, tap, text(\"into\"))", "(from, tap * 0, text(\"into\"))", [SONG]),
    ("into left out", P, "(from, tap, text(\"into\"))", "(from, tap, None)", [SONG]),
    ("cables sit among the clips", P, "i64::MIN + named(\"from\")", "0 + named(\"from\")", [SONG]),
    ("tap doesn't move a cable", P, "                    Field::own(\"tap\"),\n", "", [SONG]),
    ("places pile up", L + "line.rs", "waits.newest = Some(text)", "waits.all.push_back(text)", [LINK]),
    ("places while paused", "crates/dawai/src/owner.rs", "windows.want_places() && song.stage().is_playing()", "windows.want_places()", [DAWAI]),
]
missed = 0
for name, file, old, new, commands in FAULTS:
    path = root / file
    text = path.read_text()
    if text.count(old) != 1:
        sys.exit(f"{name}: found {text.count(old)} times in {file}")
    if look:
        continue
    began = time.time()
    try:
        path.write_text(text.replace(old, new))
        built = [subprocess.run([*c, "--no-run"], cwd=root, capture_output=True, text=True) for c in commands]
        if any(b.returncode for b in built):
            print(f"DOESN'T BUILD  {name}\n{built[0].stderr[-1500:]}")
            continue
        noticed = []
        for c in commands:
            went = subprocess.run([*c, "--no-fail-fast"], cwd=root, capture_output=True, text=True)
            noticed += [l.split()[1] for l in went.stdout.splitlines() if l.startswith("test ") and l.endswith("FAILED")]
            noticed += [l.strip() for l in went.stdout.splitlines() if l.startswith("    ") and "::" not in l and " " not in l.strip()]
            if went.returncode and not noticed:
                noticed.append("something failed")
    finally:
        path.write_text(text)
    missed += not noticed
    print(f"{'noticed' if noticed else 'MISSED '}  {name} ({time.time() - began:.0f} s): {', '.join(sorted(set(noticed)))}", flush=True)
print("every fault fits" if look else f"{missed} missed of {len(FAULTS)}")
