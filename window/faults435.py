"""Plants a fault at a time for #435 and says which test noticed. Run it in app/ of a clean copy: python3 <this file>
Never under `timeout`: it has its own limit, and always puts the files back."""
import os, re, subprocess, sys, time
LIMIT, V, L, M = 15 * 60, "views/views.tsx", "look/controls/lists.tsx", "views/model.ts"
if subprocess.run(["git", "diff", "--quiet"]).returncode: sys.exit("There are changes here that aren't committed")
CABLES, PRESS = "in a narrow window, cables to boxes out of sight", "the press that takes a notice away"
F = [
 (CABLES, None, "", ""),
 (PRESS, None, "", ""),
 (CABLES, V, "if (end < left) continue;", ""),
 (CABLES, V, "if (Math.min(x, end) < left) continue;", "if (x < left) continue;"),
 (CABLES, V, "if (Math.min(x, end) < left) continue;", "if (end < left) continue;"),
 (PRESS, L, "{ only(e); onPress(); }", "{ onPress(); }"),
 (PRESS, L, "  press.preventDefault();\n", ""),
 (PRESS, L, "{ e.preventDefault(); e.stopPropagation(); }", "{ void e; }"),
 (PRESS, L, 'removeEventListener("click", stop, true);', ""),
]
began, missed = time.time(), 0
for test, file, old, new in F:
    if time.time() - began > LIMIT: sys.exit("Out of time: the rest wasn't tried")
    src = open(file).read() if file else ""
    if file and src.count(old) != 1: print("NOT PLANTED", src.count(old), old); missed += 1; continue
    try:
        if file: open(file, "w").write(src.replace(old, new))
        r = subprocess.run(["node", "--test", "--test-name-pattern", test, "gallery/views.test.ts"], capture_output=True, text=True, timeout=180)
        out = r.stdout + r.stderr
        ran = re.search(r"(?:ℹ|#) pass (\d+)", out), re.search(r"(?:ℹ|#) fail (\d+)", out)
        ran = [int(x.group(1)) if x else -1 for x in ran]
        why = next((x.strip() for x in out.splitlines() if "AssertionError" in x or "TimeoutError" in x), "")
        good = ran == [1, 0] if not file else ran == [0, 1]
        missed += not good
        print("ok " if good else "LOOK", f"passed {ran[0]}, failed {ran[1]}", "|", f"{old[:60].strip()} -> {new[:40]}" if file else f"nothing planted: {test}", "|", why[:160], flush=True)
    except subprocess.TimeoutExpired: print("LOOK took over 180 s |", old[:60]); missed += 1
    finally:
        if file: open(file, "w").write(src)
print("git diff is", "clean" if not subprocess.run(["git", "diff", "--quiet"]).returncode else "NOT CLEAN", "| to look at:", missed)
