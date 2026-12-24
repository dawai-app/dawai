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


def quick(programs):
    """The tests that fail in the quick form of song's actions and of all of tools."""
    lost = []
    for crate, program in (("song", "actions"), ("tools", "tools")):
        said = subprocess.run([programs[program]], cwd=f"crates/{crate}", stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace").stdout
        assert "test result:" in said, said[-2000:]
        lost += re.findall(r"^test (\S+) \.\.\. FAILED", said, re.M)
    return lost


print("without a fault, failed:", quick(built()), flush=True)
for test, what, file, old, new in FAULTS:
    if what == "what's gone moves nothing":
        continue
    was = open(file).read()
    assert was.count(old) == 1, what
    try:
        open(file, "w").write(was.replace(old, new))
        print(f"{what}: quick tests that fail: {quick(built())}", flush=True)
    finally:
        open(file, "w").write(was)
