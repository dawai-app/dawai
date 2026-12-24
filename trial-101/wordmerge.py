"""wordmerge.py <file>...: redoes a clashing file's merge word by word (HEAD and MERGE_HEAD). Writes it only if no word clashes."""
import re, subprocess, sys, tempfile
from pathlib import Path
git = lambda *a: subprocess.run(["git", *a], capture_output=True, text=True, check=True).stdout
base = git("merge-base", "HEAD", "MERGE_HEAD").strip()
for f in sys.argv[1:]:
    d = Path(tempfile.mkdtemp())
    for name, rev in (("ours", "HEAD"), ("base", base), ("theirs", "MERGE_HEAD")):
        words = re.findall(r"\n|[^ \n]* |[^ \n]+", git("show", f"{rev}:{f}").replace("\\n", "\\n "))
        (d / name).write_text("".join(("\x01" if w == "\n" else w) + "\n" for w in words))
    r = subprocess.run(["git", "merge-file", "-p", str(d / "ours"), str(d / "base"), str(d / "theirs")], capture_output=True, text=True)
    if r.returncode:
        print(f, "still clashes:", r.returncode); print("\n".join(r.stdout[r.stdout.find("<<<<<<<"):].split("\n")[:60])); continue
    text = "".join("\n" if w == "\x01" else w for w in r.stdout.split("\n")[:-1]).replace("\\n ", "\\n")
    Path(f).write_text(text); print(f, "merged word by word")
