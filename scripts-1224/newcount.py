"""Per program: before from a log of plain cargo, after from the step itself. Both have to be the same."""
import re, runpy, sys, collections
old, name = collections.Counter(), None
crates = {}
for l in open(sys.argv[1]):
    if m := re.match(r"\s+Running (?:unittests )?(\S+) \(\S*/build/([^/]+)/[0-9a-f]{16}/out/([^/]+)-[0-9a-f]{16}\)", l): name = (m[2], m[3], m[1])
    elif m := re.match(r"\s+Doc-tests (\S+)", l): name = "words"
    elif m := re.match(r"test result: ok\. (\d+) passed; 0 failed; (\d+) ignored", l): old[name, "passed"] += int(m[1]); old[name, "ignored"] += int(m[2])
sys.argv = ["checks/quick/rust-test"]
got = runpy.run_path("checks/quick/rust-test")
by, new = {id(p): p for p in got["programs"]}, collections.Counter()
names = {}
for p in got["programs"]:
    file = p.start[0].rsplit("/", 1)[1].rsplit("-", 1)[0]
    names[p.name] = (p.crate, file, str(p.main.relative_to(p.folder)))
for each in got["went"]:
    key = names.get(each.name, "words")
    for what in ("passed", "ignored"): new[key, what] += each.count(what)
wrong = [(k, old[k], new[k]) for k in sorted(set(old) | set(new), key=str) if old[k] != new[k]]
total = lambda c, w: sum(n for (_, what), n in c.items() if what == w)
print(len({k for k, _ in old}), "before,", len({k for k, _ in new}), "after (the crates' words are one)")
print("before", total(old, "passed"), "passed", total(old, "ignored"), "ignored; after", total(new, "passed"), total(new, "ignored"))
print("DIFFERENT:" if wrong else "the same for each program", *wrong, sep="\n")
sys.exit(bool(wrong))
