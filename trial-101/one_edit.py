"""one_edit.py <dawai>: records, cuts and plays the slices in a single edit, on the first song, with equal parts and with hits."""
import http.client, json, re, subprocess, sys, tempfile
from pathlib import Path
from urllib.parse import urlsplit
place = Path(tempfile.mkdtemp(prefix="one-edit-")); data = place / "data"; bad = []
it = subprocess.Popen([Path(sys.argv[1]).resolve(), "--data", data, "--agents-port", "0", "--window-port", "0", "--stepped", "--songs", place / "songs", "--first-song"],
                      stdin=-1, stdout=-1, stderr=open(place / "errors", "w"), text=True, env={"HOME": str(place)})
line = it.stdout.readline()
if not line: sys.exit("didn't start: " + (place / "errors").read_text())
at = urlsplit(f"http://127.0.0.1:{json.loads(line)['agents_port']}/mcp/{(data / 'agents-key').read_text().strip()}")
def call(tool, fields):
    c = http.client.HTTPConnection(at.netloc, timeout=70)
    c.request("POST", at.path, json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": fields}}).encode(),
              {"Content-Type": "application/json", "Accept": "application/json, text/event-stream", "MCP-Protocol-Version": "2025-11-25"})
    said = c.getresponse().read().decode()
    if not said.lstrip().startswith("{"): said = [x[5:] for x in said.splitlines() if x.startswith("data:")][-1]
    r = json.loads(said); r = r.get("result") or {"isError": True, "content": [{"text": str(r)}]}
    text = "\n".join(p["text"] for p in r["content"]); print(f"\n>>> {tool} {json.dumps(fields)[:260]}\n{'REFUSED ' if r.get('isError') else ''}{text[:1500]}", flush=True)
    return bool(r.get("isError")), text
def want(ok, what):
    print(("RIGHT: " if ok else "WRONG: ") + what); ok or bad.append(what)
try:
    _, text = call("look", {}); me = (re.search(r"you(?:'re| are) \"?([A-Z]\w+)", text, re.I) or re.search(r'`?me`?[^A-Z]*([A-Z]\w+)', text)).group(1); print("ME", me)
    for n, (cut, bar) in enumerate([("8 equal", 65), ("hits", 69)]):
        name, slab = f"Chop{n}", f"Slab{n}"
        entries = [{"sample": f"{name}/{k}", "lowest": p, "highest": p, "follow": "off"} for k, p in ((1, "C2"), (2, "D2"), (3, "E2"))]
        no, said = call("edit", {"me": me, "say": f"record, cut and play, {cut}", "steps": [
            {"add": "sample", "name": name, "render": ["bass", "chord"], "bars": "17-18"},
            {"set": {f"{name}.slices": cut}},
            {"add": "track", "name": slab},
            {"add": "node", "is": "notes", "name": "Cuts", "to": slab, "set": {"until": "The end"}, "inside": [{"is": "sampler", "set": {"samples": entries}}]},
            {"add": "clip", "to": slab, "name": "Cut up", "at": f"{bar}|1", "loop": "1 bar", "for": "2 bars", "notes": "1|1 E2 1\n1|2 C2 1\n1|3 D2 1\n1|4 C2 1"}]})
        want(not no and "slices" in said, f"one edit records, cuts ({cut}) and plays")
        no, said = call("hear", {"me": me, "what": [slab], "bars": f"{bar}-{bar+1}"})
        loud = re.search(r"loudness (-?[\d.]+)", said); want(not no and bool(loud) and float(loud[1]) > -40, f"{slab} is heard: {loud and loud[1]} LUFS")
    want(len(list((place / "songs").rglob("samples/*"))) == 1, "two equal recordings share one file in the song's folder")
    no, _ = call("undo", {"me": me}); want(not no, "undo takes the whole edit back")
    _, said = call("look", {"me": me}); want("Slab1" not in said and "Slab0" in said, "only the last edit is gone")
finally: it.terminate(); it.wait(20)
print("\n" + (f"{len(bad)} WRONG: {bad}" if bad else "ALL RIGHT"), "| errors:", (place / "errors").read_text()[:400]); sys.exit(bool(bad))
