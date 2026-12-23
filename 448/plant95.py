"""Plants one fault at a time in a worktree, runs the tests that should notice, puts it back. plant.py <worktree> [n ...]
plant.py <worktree> look: only says whether each old text is there once, and builds nothing. Written at 6156025."""
import os, subprocess, sys, time
from pathlib import Path
W = Path(sys.argv[1]); T = "crates/tools/src/"; ALL = ["-p", "tools"]
F = {
1: (T+"edit.rs", "    unseen::check(call, &all)?;", "    let _ = unseen::check(call, &[]);"),
2: (T+"edit/unseen.rs", "            Step::Remove(id) => all.extend(seen.all_unseen_in(song, call.by, *id)),", "            Step::Remove(_) => {}"),
3: (T+"edit/unseen.rs", "        .filter(|(_, change)| change.number >= oldest);", "        .filter(|(_, change)| change.number >= oldest || true);"),
4: (T+"edit/notes.rs", "let gone = is.iter().filter(|((at, _), _)| is_in(*at));", "let gone = is.iter().filter(|((at, _), _)| is_in(*at) || true);"),
5: (T+"edit/act.rs", "                    if note.velocity != was.velocity {", "                    if true {"),
6: (T+"edit.rs", "if n + 1 < steps.len() {", "if n + 2 < steps.len() {"),
7: (T+"edit.rs", "Some((_, n)) => in_step(*n, said),", "Some((_, n)) => in_step(*n + 1, said),"),
8: (T+"undo.rs", "    if change.by.who != *call.by {", "    if false && change.by.who != *call.by {"),
9: (T+"undo.rs", "            has_shown(call, &refusal);", ""),
10: (T+"undo.rs", "let newest = refusal.causes.iter().filter_map(|cause| cause.change).max();", "let newest = refusal.causes.iter().filter_map(|cause| cause.change).min();"),
11: (T+"undo.rs", "        _ if more > 0 =>", "        _ if more > 99 =>"),
12: (T+"undo.rs", "refusal.causes.iter().all(is_own)", "refusal.causes.iter().any(is_own)"),
13: (T+"seen.rs", "change.by.who != *me && change.number > seen", "change.number > seen"),
14: (T+"names.rs", "find(|id| Some(**id) != is);", "find(|_| is.is_none());"),
15: (T+"heard.rs", "title: title.map(titled).transpose()?.flatten(),", "title: title.map(str::to_string),"),
16: (T+"edit.rs", "            can_be_counted(&after).map_err(|no| in_step(n, no))?;", "            let _ = can_be_counted(&after);"),
17: (T+"edit.rs", "    not_too_much(&steps)?;", "    let _ = not_too_much(&steps);"),
18: (T+"undo.rs", "                plain_spaces(&dawais_title(song, change))", "                plain_spaces(&title_of(song, change))"),
19: (T+"seen.rs", "        *shown = number.max(*shown);", "        *shown = newest(song);"),
20: (T+"heard.rs", "    if is_unheard(song.records(), facts.unwrap_or_default()) {", "    if false && is_unheard(song.records(), facts.unwrap_or_default()) {"),
21: (T+"names.rs", "one.copied().filter(|_| clips && clips_launch)", "one.copied().filter(|_| clips || clips_launch)"),
}
for n in [int(x) for x in sys.argv[2:] if x != "look"] or F:
    f, a, b = F[n]; p = W/f; old = p.read_text(); there = old.count(a)
    if there != 1 or "look" in sys.argv: print(n, "there" if there == 1 else f"THERE {there} TIMES: write it again"); continue
    p.write_text(old.replace(a, b)); s = time.time()
    try: r = subprocess.run(["cargo", "test", "--locked", *ALL], cwd=W, capture_output=True, text=True, env={**os.environ, "CARGO_INCREMENTAL": "0", "CARGO_BUILD_JOBS": "3"})
    finally: p.write_text(old)
    out = r.stdout + r.stderr; bad = [l for l in out.splitlines() if l.startswith("test ") and l.endswith("FAILED")]
    print(n, "noticed" if bad else "COMPILE?" if r.returncode else "NOT NOTICED", f"{time.time() - s:.0f} s", bad[:4] or (out[-300:] if r.returncode else ""), flush=True)
