#!/usr/bin/env python3
"""instructions-383 <SKILL.md> <the built dawai>
Plays every example in the instructions (#383) on a dawai, and prints each call, its reply and whether that's what the
instructions say. It starts that dawai itself: in a new folder, removed at the end, on free ports, with no sound.

DAWAI_ADDRESS=<address with the key> instructions-383 <SKILL.md>
The same on a dawai that's already running, a fresh one, without what needs Play. It changes that song.

The address and the key are never printed. It needs only Python 3. Never merged."""
import builtins, http.client, json, os, re, shutil, subprocess, sys, tempfile
from pathlib import Path
from urllib.parse import urlsplit

SECOND = 48000
given = os.environ.get("DAWAI_ADDRESS")
if len(sys.argv) != (2 if given else 3):
    sys.exit(__doc__)
text, program = Path(sys.argv[1]).read_text(), None if given else Path(sys.argv[2]).resolve()
place = Path(tempfile.mkdtemp(prefix="dawai-383-"))
wrong, count, dawai, address = [], 0, None, given and urlsplit(given)


def print(*said):
    said = " ".join(map(str, said))
    if address:
        said = said.replace(address.path.rpartition("/")[2], "[key]").replace(address.netloc, "[address]")
    builtins.print(said, flush=True)


def start(*song):
    how = [program, "--data", place / song[0].strip("-"), "--agents-port", "0", "--window-port", "0", "--stepped", *song]
    it = subprocess.Popen(how, stdin=-1, stdout=-1, stderr=open(place / "errors", "w"), text=True, env={"HOME": str(place)})
    line = it.stdout.readline()
    if not line:
        return it, None
    key = next(place.glob("*/agents-key")).read_text().strip()
    return it, urlsplit(f"http://127.0.0.1:{json.loads(line)['agents_port']}/mcp/{key}")


def ask(**what):
    dawai.stdin.write(json.dumps(what) + "\n")
    dawai.stdin.flush()
    return json.loads(dawai.stdout.readline())


def send(method, params, id=1):
    line = http.client.HTTPConnection(address.netloc, timeout=60)
    headers = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream", "MCP-Protocol-Version": "2025-11-25"}
    body = {"jsonrpc": "2.0", "method": method, "params": params} | ({"id": id} if id else {})
    line.request("POST", address.path, json.dumps(body).encode(), headers)
    reply = line.getresponse()
    said = reply.read().decode()
    if reply.status >= 300:
        raise RuntimeError(f"dawai answered with HTTP {reply.status}. {said}")
    if "event-stream" in (reply.getheader("Content-Type") or ""):
        said = [x[5:] for x in said.splitlines() if x.startswith("data:")][-1]
    return json.loads(said) if id else None


def call(why, tool, fields, refused=False, has=()):
    """`has`: words the reply must have."""
    global count
    count += 1
    answer = send("tools/call", {"name": tool, "arguments": fields})
    result = answer.get("result") or {"content": [{"text": answer["error"]["message"]}], "isError": True}
    said = "\n".join(part["text"] for part in result["content"])
    was = bool(result.get("isError"))
    faults = [f"it was {'refused' if was else 'taken'}"] if was != refused else []
    faults += [f'"{word}" isn\'t in the reply' for word in has if word.lower() not in said.lower()]
    print(f"\n=== {count}. {why}\n>>> {tool} {json.dumps(fields, ensure_ascii=False)}\n{said}")
    print("--- AS THE TEXT SAYS" if not faults else "--- NOT AS THE TEXT SAYS: " + "; ".join(faults))
    if faults:
        wrong.append(f"{count}. {why}: {'; '.join(faults)}")
    return said


def edit(why, *steps, me=None, refused=False, has=(), **more):
    return call(why, "edit", {"me": me or one, "say": why[:80], "steps": list(steps), **more}, refused, has)


def number(said):
    return int(re.search(r"#(\d+)", said)[1])


def name(said):
    found = re.search(r"You are \"?([A-Z]\w+)", said)
    return found[1] if found else sys.exit("The first look gave no name:\n" + said)


try:
    if not given:
        for song in (["--first-song"], ["--test-song", "1"]):
            dawai, address = start(*song)
            if address:
                break
        else:
            sys.exit("dawai didn't start: " + (place / "errors").read_text())
    hello = send("initialize", {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "agent", "version": "1"}})
    send("notifications/initialized", {}, None)
    tools = {tool["name"]: tool for tool in send("tools/list", {})["result"]["tools"]}
    print("The tools:", ", ".join(tools))
    lands = "not while the music is playing" not in hello["result"]["instructions"]
    when = "when" in tools["edit"]["inputSchema"]["properties"]
    print("A change is heard while it plays (#97):", "yes" if lands else "no", "\nThe tools take `when`:", "yes" if when else "no", "\n\n" + hello["result"]["instructions"])

    first = call("The first look gives a name", "look", {})
    one = name(first)
    two = name(call("A second agent gets another name", "look", {}))
    if one == two:
        wrong.append("both agents got the same name")

    # In First song, Metal is empty until bar 17. In the test song every track is empty from bar 3 on.
    if "Metal" in first:
        real = {"bass/Verse": "bass@1", "tune/Verse": "metal@17", "tune/filter": "bass/filter", "tune.level": "bass.level", "tune": "metal", "17|1": "1|1"}
        track, clip = "metal", "metal@1"
    else:
        real = {"bass/Verse": "bass@1", "tune/Verse": "tune@1"}
        track, clip = "tune", "tune@17"
    later, empty = "33|1", 81

    # The examples as they're written, with this song's names in place of the made-up ones.
    def ours(x):
        if isinstance(x, dict):
            return {ours(k): ours(v) if k not in ("say", "name", "notes", "are") or k == "notes" and "\n" not in v else v for k, v in x.items()}
        if isinstance(x, list):
            return [ours(v) for v in x]
        for made_up, it in real.items():
            if isinstance(x, str) and (x == made_up or x.startswith(made_up + ".")):
                return it + x[len(made_up):]
        return x

    call("Two things in full, as in Start by looking", "look", {"me": one, "at": ["bass", real["tune/Verse"]]})
    blocks = [json.loads(block) for block in re.findall(r"```json\n(.*?)```", text, re.S)]
    if not blocks:
        wrong.append("the instructions have no examples")
    for block in blocks:
        call("EXAMPLE: " + block["say"], "edit", ours(block) | {"me": one, "say": block["say"]})
    call("The bass and the new clip, as they are now", "look", {"me": one, "at": ["bass@1", clip]})

    edit("also: adds to a clip", {"notes": clip, "also": "2|1 Bb4 .5 v70"})
    edit("without: takes a note out", {"notes": clip, "without": "1|3 C5"})
    edit("for: makes the clip last another length", {"set": {clip + ".for": "8 bars"}})
    edit("at: moves the clip", {"set": {clip + ".at": later}})
    moved = f"{track}@{later.split('|')[0]}"
    call("The clip after those four", "look", {"me": one, "at": [moved]})

    edit("REFUSAL: two clips on one track can't overlap", {"add": "clip", "to": track, "name": "Too close", "at": later, "loop": "1 bar", "for": "2 bars", "notes": "1|1 C5 1"}, refused=True)

    if track == "metal":  # In First song, clips share names. Pad has two on the timeline and one in the grid, which nobody can hear yet.
        call("REFUSAL: a name that several clips share", "look", {"me": one, "at": ["bass/Answer"]}, refused=True, has=("at 1|1", "at 37|1"))
        call("REFUSAL: also when only one of them is in the grid", "look", {"me": one, "at": ["pad/Held"]}, refused=True, has=("at 33|1", "at 57|1", "in Quiet, not heard until clips can be launched"))
        call("REFUSAL: main, while a section and a row are called Main too", "edit", {"me": one, "steps": [{"set": {"main.name": "Drop"}}]}, refused=True, has=("the section Main", "the row Main", "for the final mix, write Master"))
        call("Before a / it can only be the final mix", "look", {"me": one, "at": ["main/limiter"]}, has=("Limiter",))
        call("And Master works", "look", {"me": one, "at": ["Master"]}, has=("Master",))
        silent = re.search(r"Held \((c\d+)\) in Quiet", first)[1]
        edit("A clip in the grid, by its id, can be changed. The reply says it isn't heard", {"notes": silent, "also": "1|1 A2 1"}, has=("isn't heard until clips can be launched",))

    level = lambda db: {"set": {"bass.level": f"{db} dB"}}
    call("The second agent looks at the bass before it changes it", "look", {"me": two, "at": ["bass"]})
    edit("The second agent turns the bass down", level(-14), me=two)
    edit("REFUSAL: someone else changed the same thing. It shows how it is now", level(-6), refused=True, has=(two, "-14"))
    edit("The same edit again is taken, and replaces theirs", level(-6))

    if "undo" in tools:
        call("undo takes back the last edit", "undo", {"me": one})
        call("The bass is at -14 dB again", "look", {"me": one, "at": ["bass.level"]}, has=("-14",))
        mine = number(edit("The first agent turns it to -8", level(-8)))
        call("The second agent looks", "look", {"me": two, "at": ["bass"]})
        theirs = number(edit("The second agent turns it to -10", level(-10), me=two))
        call("REFUSAL: someone has changed the same thing since", "undo", {"me": one, "change": mine}, refused=True, has=(two,))
        call("REFUSAL: undo takes back only your own", "undo", {"me": one, "change": theirs}, refused=True)
        call("The first agent looks again", "look", {"me": one, "at": ["bass"]})
    else:
        wrong.append("there's no undo in this dawai, so nothing about undo was tried")

    if not dawai:
        print("\nNot tried, because this dawai was already running: anything that needs Play.")
        sys.exit(bool(wrong))

    print("\nPlay:", ask(do="play"), ask(do="go on", samples=SECOND // 10))
    if track == "metal":
        said = edit("The same while it plays: it never says it's heard at the next Play", {"notes": silent, "without": "1|1 A2"}, has=("isn't heard until clips can be launched",))
        if "next time Play" in said:
            wrong.append(f"{count}. it says that a clip in the grid is heard the next time Play is pressed")
    pan = {"set": {f"{track}.pan": "20 %"}}
    said = edit("An edit while it plays, " + ("on the next bar" if lands else "heard the next time Play is pressed"), pan, has=("lands at bar",) if lands else ("next time Play is pressed",))
    if lands:
        if when:
            edit("now: a small correction", {"set": {f"{track}.pan": "10 %"}}, when="now")
        ask(do="pause")
        edit("THE JAM: one clip on each track, from an empty bar", *[{"add": "clip", "to": to, "name": "Jam", "at": f"{empty}|1", "loop": "4 bars", "for": "200 bars", "notes": "1|1 A2 .5\n2|1 A2 .5\n3|1 A2 .5\n4|1 A2 .5"} for to in ("bass", track)])
        ask(do="play")
        bar, landed = 0, []
        for _ in range(600):  # seconds of music, at the most
            bar = ask(do="what's sounding")["bar"]
            if bar > empty:
                break
            ask(do="go on", samples=SECOND)
        top, how = (empty + 4, {"when": "loop"}) if when else (bar + 1, {})
        said = edit(f"THE JAM: a change that comes in {'at the top of the next round' if when else 'on the next bar'}", {"notes": "bass/Jam", "bars": "3-4", "are": "3|1 C3 .5\n4|1 C3 .5"}, has=(f"lands at bar {top},",), **how)
        jam = number(said)
        for _ in range(12):
            landed += ask(do="go on", samples=SECOND).get("landed", [])
        now = ask(do="what's sounding")
        print(f"\nThe jam was at bar {bar}. Landed in the next 12 seconds: {landed}. Now: {now}")
        if jam not in landed:
            wrong.append(f"the jam's change #{jam} hadn't landed after 12 seconds")
    ask(do="pause")
    if not when:
        edit("when is refused, because this dawai doesn't have it", pan, when="loop", refused=True, has=('no field "when"',))
    print("\nhow are you:", ask(do="how are you"))
finally:
    if dawai:
        dawai.kill()
        dawai.wait()
    broke = sys.exc_info()[0] not in (None, SystemExit)
    if broke:
        wrong.append("the script stopped before the end")
    print(f"\n{'=' * 30}\n{count} calls. " + ("NOT AS THE TEXT SAYS:" if wrong else "Everything tried is as the text says."))
    print("\n".join(wrong))
    shutil.rmtree(place, ignore_errors=True)
sys.exit(bool(wrong))
