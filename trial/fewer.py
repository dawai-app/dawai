"""How long the three long tests take with the old and new numbers, and whether five faults are still noticed (#578)."""
import json, os, re, subprocess, time

OUTCOME = ("song", "actions", "an_outcome_misses_nothing_the_edit_did_further_on_in_full", "OUTCOME", 1000, 200)
AGENTS = ("tools", "tools", "tries::whatever_agents_send_the_song_goes_on_in_full", "AGENTS", 150, 40)
LOOK = ("tools", "tools", "look::tests::anything_in_random_songs_can_be_read_in_full", "LOOK", 20, 6)
O, T = "crates/song/src/actions/outcome.rs", "crates/tools/src/"
FAULTS = [
    (OUTCOME, "what's new can go nowhere", O, "go_nowhere.retain(|id| !touched.made.contains(id));", ""),
    (OUTCOME, "what's gone moves nothing", O, "lost.filter(|id| !self.gone.contains(id)).collect()", "lost.collect()"),
    (AGENTS, "any place", T + "places.rs", "match at.0 <= song::LONGEST {", "match true {"),
    (AGENTS, "any signature", T + "edit/values.rs", "allowed.then_some(n)", "{ let _ = allowed; Some(n) }"),
    (LOOK, "a page may be too long", T + "look/page.rs", "let mut room = most - FOR_THE_REST;", "let mut room = most + FOR_THE_REST;"),
]


def built():
    said = subprocess.run(["cargo", "test", "--locked", "-p", "song", "-p", "tools", "--lib", "--test", "actions", "--no-run", "--message-format=json-render-diagnostics"], stdout=subprocess.PIPE, text=True, check=True).stdout
    return {m["target"]["name"]: m["executable"] for m in map(json.loads, said.splitlines()) if m.get("executable")}


def ran(programs, test, first=None, songs=None):
    crate, program, name, words, *_ = test
    env = dict(os.environ)
    if first is not None:
        env[words + "_SEED"] = str(first)
    if songs is not None:
        env[words + "_SONGS"] = str(songs)
    p = subprocess.Popen([programs[program], "--ignored", "--exact", name], cwd=f"crates/{crate}", env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
    said = p.stdout.read()
    _, status, used = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert "1 passed" in said or "1 failed" in said, said
    return p.returncode == 0, used.ru_utime + used.ru_stime, said


programs = built()
for test in (OUTCOME, AGENTS, LOOK):
    for songs in test[4:]:
        good, seconds, said = ran(programs, test, None, songs)
        print(f"{'passed' if good else 'FAILED'} {test[2]}, {songs} songs: {seconds:.1f} s of processor time", flush=True)
        if not good:
            print(said, flush=True)
for test, what, file, old, new in FAULTS:
    was = open(file).read()
    assert was.count(old) == 1, (what, was.count(old))
    try:
        open(file, "w").write(was.replace(old, new))
        programs = built()
        few = [ran(programs, test, first) for first in (None, 1000, 2000, 3000, 4000)]
        many = ran(programs, test, None, test[4])
        why = next((re.search(r"panicked at.*\n.{0,200}", said) for good, _, said in few + [many] if not good), None)
        print(f"{what}: noticed in {sum(not good for good, *_ in few)} of 5 runs with {test[5]} songs; with {test[4]}: {'no' if many[0] else 'yes'}. {why[0] if why else ''}", flush=True)
    finally:
        open(file, "w").write(was)
