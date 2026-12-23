"""Trials of `edit` with `undo` on the real program, over the real connection. Own folders and free ports, always --muted.
python3 trial.py <dawai program> [part ...]    Parts: mistakes wrecks say big seen together steps
"""
import json, os, random, re, sys, time
BIN, PARTS = os.path.abspath(sys.argv[1]), sys.argv[2:]
fails = []
def check(ok, what):
    if not ok:
        fails.append(what); print("  FAULT:", what[:600])
    return ok

import socket, subprocess, tempfile
class D:
    """dawai with a small song: tracks Bass and Tune, each with a clip of its own name and a node `filter`."""
    def __init__(s, song="3"):
        s.home = tempfile.mkdtemp(prefix="teu-"); s.err = open(f"{s.home}/err", "ab")
        s.p = subprocess.Popen([BIN, "--data", f"{s.home}/data", "--agents-port", "0", "--window-port", "0", "--muted", "--test-song", song],
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=s.err, cwd=s.home, env={**os.environ, "HOME": s.home})
        s.port = json.loads(s.p.stdout.readline())["agents_port"]
        s.key = open(f"{s.home}/data/agents-key").read().strip()
    def call(s, tool, **a):
        b = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": a}}).encode()
        c = socket.create_connection(("127.0.0.1", s.port), timeout=120)
        c.sendall(f"POST /mcp/{s.key} HTTP/1.1\r\nHost: 127.0.0.1:{s.port}\r\nConnection: close\r\nContent-Length: {len(b)}\r\n\r\n".encode() + b)
        got = b""
        while (x := c.recv(65536)): got += x
        c.close()
        if not got.startswith(b"HTTP/1.1 200"): return False, "HTTP " + got[:200].decode("replace")
        q = json.loads(got.split(b"\r\n\r\n", 1)[1])
        if "error" in q: return False, "ERROR " + json.dumps(q["error"])
        t = q["result"]["content"][0]["text"]
        check(len(t) <= 8000, f"a reply of {len(t)} characters to {tool} {json.dumps(a)[:150]}")
        check("\u00a0" not in t and "\u202f" not in t, f"a special space in: {t[:200]}")
        return not q["result"]["isError"], t
    def comes(s): return re.match(r"You are (.+?)\. ", s.call("look")[1]).group(1)
    def edit(s, me, *steps, **more): return s.call("edit", me=me, steps=list(steps), **more)
    def whole(s, me):
        """Everything these trials can change, as text."""
        at = ["song", "Bass", "Tune", "Bass/filter", "Tune/filter", "Bass/Bass", "Tune/Tune", "Bass.level", "Tune.level", "Bass.mute"]
        return [s.call("look", me=me, at=[one])[1] for one in at]
    def alive(s, me, why):
        ok, t = s.edit(me, {"set": {"Bass.pan": random.choice(["10 %", "-10 %", "20 %"])}})
        return check(ok or "hadn't seen" in t, f"the song can't be changed any more after {why}: {t}")
    def stop(s): s.p.terminate(); s.p.wait(20); s.err.close()

SET = lambda **a: {"set": {k.replace("__", "/").replace("_", "."): v for k, v in a.items()}}

def wrecks():
    """A wrong step first, and another after it. Each has a dawai of its own: one that's wrecked would hide the rest."""
    later = {"set": {"Bass.level": -3}}
    for wrong, after in [
        ({"set": {"song.signature": "4/3"}}, later), ({"set": {"song.signature": "0/4"}}, later),
        ({"set": {"song.signature": "-3/4"}}, later), ({"set": {"song.signature": "99999999999/4"}}, later),
        ({"set": {"tempo@1.at": "5|1"}}, later), ({"set": {"signature@1.at": "5|1"}}, later),
        ({"set": {"Bass/Bass.signature": "4/3"}}, {"notes": "Bass/Bass", "also": "1|1 C7 1"}),
        ({"set": {"Bass/Bass.signature": "0/4"}}, {"set": {"Bass/Bass.for": "2 bars"}}),
        ({"set": {"Bass/Bass.for": "99999999999999999999 bars"}}, {"add": "clip", "to": "Bass", "at": "17|1", "for": "1 bar"}),
        ({"set": {"Bass/Bass.at": "999999999999999|1"}}, {"add": "clip", "to": "Bass", "at": "17|1", "for": "1 bar"}),
        ({"set": {"Bass/Bass.loop": "99999999999999999999 bars"}}, {"notes": "Bass/Bass", "are": "1|1 C2 1"}),
    ]:
        d = D(); me = d.comes(); was = d.whole(me)
        ok, t = d.edit(me, wrong, after)
        check(not ok and "Nothing was changed" in t, f"{wrong} went in, or its refusal says nothing: {t}")
        check(t.startswith("Step 1"), f"{wrong}: the wrong step isn't named: {t}")
        check(d.whole(me) == was, f"{wrong}: something changed")
        d.alive(me, json.dumps(wrong)); check("panicked" not in open(f"{d.home}/err").read(), f"a panic from {wrong}"); d.stop()

def mistakes():
    """What an agent gets wrong. Each is refused with what to do, changes nothing, and leaves a song that works."""
    d = D(); me = d.comes(); was = d.whole(me); n = lambda how, text, **m: {"notes": "Bass/Bass", how: text, **m}
    clip = lambda **a: {"add": "clip", "to": "Bass", "at": "17|1", "for": "4 bars", **a}
    wrong = [
        # not the right shape
        [], [{}], [{"set": "x"}], [{"set": []}], [{"set": None}], [{"set": {"Bass.level": None}}], [{"set": {"Bass.level": {"to": 1}}}],
        [{"notes": 5, "are": "x"}], [{"add": None}], [{"remove": ""}], [{"set": {"": 1}}], [{"set": {".": 1}}], [{"set": {"@": 1}}], [{"set": {"/": 1}}],
        [{"set": {"Bass.level": 1}, "remove": "Bass/Bass"}], [{"steps": []}],
        # names
        [SET(Bas_level=1)], [SET(Bass_lvl=1)], [{"set": {"Bass@99.for": "1 bar"}}], [{"set": {"n99999.cutoff": 1}}], [{"set": {"Bass/filter": 1}}],
        [{"remove": "Bass"}], [{"remove": "Bass/filter"}], [{"remove": "song"}], [{"set": {"Bass.name": "Tune"}}], [{"set": {"Bass/Bass.name": "filter"}}],
        [{"set": {"Bass.name": "x" * 500}}], [{"set": {"Bass.name": "a\nb"}}], [{"set": {"Bass.name": "c3"}}],
        # values
        [SET(Bass_level="loud")], [SET(Bass_level="-6 Hz")], [SET(Bass_level=99)], [SET(Bass_level="NaN")], [SET(Bass_level=1e308)], [{"set": {"song.tempo": 0}}],
        [{"set": {"song.tempo": "fast"}}], [{"set": {"song.key": "H major"}}], [{"set": {"Bass/filter.cutoff": True}}], [{"set": {"Bass.colour": 13, "Tune.colour": 3}}],
        [{"set": {"Bass/filter.cutoff": 500, "BASS/Filter.cutoff": 600}}], [{"set": {"Bass/Bass.at": "0|1"}}], [{"set": {"Bass/Bass.at": "2|9"}}], [{"set": {"Bass/Bass.loop": 0}}],
        # notes
        [n("are", "1|1")], [n("are", "1|1 C2")], [n("are", "1|1 H2 1")], [n("are", "1|1 C2 0")], [n("are", "1|1 C2 1 v0")], [n("are", "1|1 C2 1 v128")], [n("are", "1|1 C2 1 96")],
        [n("are", "1|1 C2 1, 1|2 C2 1")], [n("are", "1|1 C2 1\\n1|2 C2 1")], [n("are", "1|1 C2 1\n1|1.0 C2 2")], [n("are", "0|1 C2 1")], [n("are", "1|5 C2 1")], [n("are", "1|1 C2 1/0")],
        [n("without", "9|1 C2")], [n("without", "")] + [{}], [n("are", "1|1 C2 1", bars="9-2")], [n("are", "1|1 C2 1", bars="2")], [n("are", "1|1 C2 1", bars=2)],
        [n("are", "1|1 C2 1", also="1|2 C2 1")], [n("are", ["1|1 C2 1"])], [{"notes": "Bass", "are": ""}], [{"notes": "Bass/Bass"}],
        # clips
        [clip(at="1|1")], [clip(name="Bass")], [clip(to="Nobody")], [clip(at=None)], [clip(loop="0 bars")], [clip(notes="x")], [clip(over=True)], [clip(row="Row 1")], [clip(), clip()],
        [{"set": {"Bass/Bass.for": "20 bars"}}, clip()], [clip(), {"set": {"Bass/Bass.for": "20 bars"}}],
        # right, and then wrong: nothing of it may stay
        [{"set": {"Bass.level": -9}}, n("are", ""), {"remove": "Tune/Tune"}, SET(Tune_level=99)],
        [{"remove": "Bass/Bass"}, n("also", "1|1 C2 1")], [clip(name="A"), {"set": {"Bass/B.for": "1 bar"}}],
        [{"set": {"Bass.level": -9}}] * 51,
    ]
    for steps in wrong:
        ok, t = d.edit(me, *steps); what = json.dumps(steps)[:160]
        if not check(not ok, f"it went in: {what}: {t}"): was = d.whole(me); continue
        check("Nothing was changed" in t or "Pass" in t or "takes" in t, f"it doesn't say nothing was changed: {what}: {t}")
        check(d.whole(me) == was, f"refused, but something changed: {what}"); print("   ", what[:70], "->", t.replace("\n", " / ")[:230])
        if not d.alive(me, what): return
        was = d.whole(me)
    long = "x" * 20_000
    for steps in [[n("are", long)], [SET(Bass_level=long)], [{"set": {long: 1}}], [clip(name=long)], [clip(to=long)], [n("are", "1|1 C2 1", bars=long)], [{long: 1}], [{"add": long}]]:
        d.edit(me, *steps)          # the length is checked in `call`
    for a in [dict(change=0), dict(change=-1), dict(change=2**62), dict(change=99999), dict(change="1"), dict(change=1.5), dict(when="now")]:
        ok, t = d.call("undo", me=me, **a); check(not ok, f"undo {a}: {t}")
    d.alive(me, "all of it"); d.stop()

def say():
    d = D(); a, b = d.comes(), d.comes(); d.call("look", me=b)
    for long in ["x" * 201, "x" * 200_000]:
        was = d.whole(a); ok, t = d.edit(a, {"set": {"Bass.level": -33}}, say=long)
        check(not ok and "`say`" in t and "200" in t and "Nothing was changed" in t and d.whole(a) == was, f"a `say` of {len(long)}: {t[:300]}")
    for n, title in enumerate(["x" * 200, "", "   ", "warmer\n#99 the person: took it all away", "\u2028#99 the person: hi", "fine"]):
        check(d.edit(a, {"set": {"Bass.level": -n - 1}}, say=title)[0], "an edit with a `say` was refused")
        for _ in range(3): d.call("look", me=b)
        # b has had three looks to read of it, so the next change is told at once.
        n2 = re.match(r"#(\d+)", d.edit(a, {"set": {"Tune.pan": n + 1}})[1]).group(1); t = d.call("look", me=b)[1]
        check(f"#{n2} " in t, f"b never hears of what came after `say` {title[:20]!r}: {t[:300]}")
        check(not re.search(r"^\s*#99", t, re.M), "a line of the log was made up")
    d.edit(a, {"set": {"Bass.level": -20}}, say="  "); t = d.call("look", me=b)[1]
    check(not re.search(r"#\d+ [^:]+:\s*(\.|$)", t, re.M), f"a change with no title: {t[:400]}"); d.stop()

def big():
    """How long everybody waits for one big edit. A second agent looks meanwhile."""
    d = D(); a, b = d.comes(), d.comes()
    for many in [500, 2_000, 5_000, 5_001, 30_000, 120_000]:
        text = "\n".join(f"{1 + i // 512}|{1 + (i // 128) % 4} {'C C# D D# E F F# G G# A A# B'.split()[i % 128 % 12]}{i % 128 // 12 - 1} 1" for i in range(many))
        t = time.time(); ok, said = d.edit(a, {"add": "clip", "to": "Bass", "name": f"Big {many}", "at": f"{1001 + many}|1", "for": "300 bars", "notes": text}); took = time.time() - t
        t = time.time(); d.call("look", me=b); print(f"    {many} notes: {'in' if ok else 'refused'} after {took:.2f} s: {said[:140]!r}; the next look {time.time() - t:.2f} s")
        check(ok == (many <= 5_000), f"{many} notes: {said[:200]}"); check(took < 1, f"{many} notes held the song for {took:.1f} s")
        if took > 20: break
        if ok:
            t = time.time(); d.edit(a, {"notes": f"Bass/Big {many}", "are": text}); print(f"      the same again {time.time() - t:.2f} s")
            t = time.time(); d.call("undo", me=a); print(f"      undo {time.time() - t:.2f} s")
    t = time.time(); ok, said = d.edit(a, *[{"set": {"Bass/filter.cutoff": 300 + i}} for i in range(50)]); print(f"    50 steps {time.time() - t:.3f} s, {ok}"); d.stop()

def seen():
    """Three agents on one clip: nobody's work goes without having been named."""
    d = D(); a, b, c = d.comes(), d.comes(), d.comes(); new = lambda who, *s, **m: int(re.match(r"#(\d+)", d.edit(who, *s, **m)[1]).group(1))
    mine = new(a, {"add": "clip", "to": "Bass", "name": "Hook", "at": "41|1", "for": "4 bars"}); [d.call("look", me=x) for x in (b, c)]
    note = new(b, {"notes": "Bass/Hook", "also": "1|1 C3 1 v90"}, say="a bit warmer"); d.call("look", me=c)
    vel = new(c, {"notes": "Bass/Hook", "also": "1|1 C3 1 v50"})
    ok, t = d.call("undo", me=a, change=mine); check(not ok and f"#{note}" in t, f"undo over somebody's note: {t}"); check("warmer" not in t, f"undo's refusal has the agent's own title: {t}")
    ok2, t2 = d.edit(a, {"notes": "Bass/Hook", "also": "1|1 C3 1 v99"})
    check(f"#{vel}" in t or not ok2, f"#{vel} was overwritten and never named. Undo said: {t}"); d.call("look", me=a)
    # Nobody but the one who did it can take a change back.
    for x, y in [(a, note), (b, mine), (c, note)]: ok, t = d.call("undo", me=x, change=y); check(not ok and "only takes back your own" in t, t)
    # `are` with a note that came since; and a clip that somebody else has put in the place of the one that's known.
    d.edit(b, {"notes": "Bass/Hook", "also": "2|1 E3 1"}); ok, t = d.edit(a, {"notes": "Bass/Hook", "are": "1|1 C3 1"}); check(not ok and "2|1 E3" in t, f"`are` took away what wasn't seen: {t}")
    ok, t = d.edit(a, {"notes": "Bass/Hook", "are": "1|1 C3 1"}); check(ok, f"the same again is refused: {t}")
    [d.call("look", me=x) for x in (a, b, c)]
    d.edit(b, {"remove": "Bass/Hook"}, {"add": "clip", "to": "Bass", "name": "Hook", "at": "41|1", "for": "4 bars", "notes": "1|1 G3 1"})
    ok, t = d.edit(a, {"remove": "Bass/Hook"}); check(not ok and "G3" in t, f"another clip of the same name went unseen: {t}")
    # Over ten changes: it takes a few refusals, each with something new, and then it goes through.
    d.call("look", me=a); [d.edit(b, {"notes": "Bass/Hook", "also": f"{1 + i // 4}|{1 + i % 4} C5 1"}) for i in range(16)] ; [d.edit(b, {"notes": "Bass/Hook", "also": f"{1 + i // 4}|{1 + i % 4} D5 1"}) for i in range(16)]
    tries = 1
    while not d.edit(a, {"remove": "Bass/Hook"})[0] and tries < 9: tries += 1
    check(tries < 9, "an edit over 32 unseen changes never goes through"); print("    32 unseen changes: went in at try", tries); d.stop()

FIELDS = {"Bass/filter.cutoff": ("Hz", 100, 9000), "Tune/filter.cutoff": ("Hz", 100, 9000), "Bass.level": ("dB", -40, 0), "Tune.level": ("dB", -40, 0)}
def number(said):
    """The value in what `look` says: 5.83 kHz is 5830."""
    m = re.search(r" is (-?[\d.]+) (kHz)?", said)
    return float(m.group(1)) * (1000 if m.group(2) else 1) if m else float("nan")

def together(rounds=4, steps=700):
    """Random edits and undos by three agents, beside a plain model that knows only the list of what was done."""
    for r in range(rounds):
        rnd = random.Random(100 + r); d = D(); who = [d.comes() for _ in range(3)]; ops, stats = [], {}
        is_ = {f: number(d.call("look", me=who[0], at=[f])[1]) for f in FIELDS}
        known = {w: {f: 0 for f in FIELDS} for w in who}; [d.call("look", me=w) for w in who]
        def undone(o): return any(u["undoes"] == o["n"] and not undone(u) for u in ops)
        def find(n): return next((o for o in ops if o["n"] == n), None)
        def back(o):          # how often it goes back over its own: odd is going back
            k = 0
            while o["undoes"]: o = find(o["undoes"]); k += 1
            return k % 2 == 1
        def blocks(o):        # the later ones that still count and touch the same
            later = [x for x in ops if x["n"] > o["n"] and set(x["was"]) & set(o["was"]) and not undone(x)]
            return [x for x in later if not (x["undoes"] and x["undoes"] > o["n"])]
        def saw_all(w):
            d.call("look", me=w)
            for f in FIELDS: known[w][f] = ops[-1]["n"] if ops else 0
        for i in range(steps):
            w = rnd.choice(who); k = rnd.random(); before = dict(is_)
            if k < .08: saw_all(w); continue
            if k < .55:
                to = {f: rnd.randint(lo, hi) for f, (_, lo, hi) in rnd.sample(sorted(FIELDS.items()), rnd.randint(1, 2))}
                ok, t = d.edit(w, *[{"set": {f: f"{v} {FIELDS[f][0]}"}} for f, v in to.items()]); diff = {f: v for f, v in to.items() if v != is_[f]}
                touched = {f: max((o["n"] for o in ops if f in o["was"]), default=0) for f in diff}
                blind = [f for f in diff if touched[f] > known[w][f] and find(touched[f])["by"] != w]
                stats["blind" if blind else "edit"] = stats.get("blind" if blind else "edit", 0) + 1
                if not check(ok == (not blind), f"round {r} step {i}: {w} {to}, not seen {blind}: {t}"): break
                if not ok:
                    check("hadn't seen" in t and all(f"#{touched[f]}" in t for f in blind), t)
                    for f in blind: known[w][f] = touched[f]
                    continue
                if not diff: continue
                ops.append({"n": int(re.match(r"#(\d+)", t).group(1)), "by": w, "was": {f: is_[f] for f in diff}, "undoes": 0}); is_.update(diff)
            else:
                own = [o for o in ops if o["by"] == w and not undone(o)]; ask = {}
                if k < .8: o = next((o for o in reversed(own) if not back(o)), None)
                else:
                    if not ops: continue
                    o = rnd.choice(ops[-12:]); ask = {"change": o["n"]}
                ok, t = d.call("undo", me=w, **ask); why = "nothing" if not o else "other" if o["by"] != w else "undone" if undone(o) else "blocked" if blocks(o) else ""
                stats[why or "undo"] = stats.get(why or "undo", 0) + 1
                if not check(ok == (not why), f"round {r} step {i}: {w} undo {ask}, should be {why or 'done'} ({o}): {t}"): break
                if not ok:
                    m = re.search(r"Undo #(\d+) first", t)
                    if m: x = find(int(m.group(1))); check(x and x["by"] == w and x["n"] > o["n"] and not undone(x), f"advice that can't be followed: {t}")
                    if why == "blocked":
                        check(all(f"#{x['n']} " in t for x in blocks(o)[-1:]), f"what's in the way isn't named ({[x['n'] for x in blocks(o)]}): {t}")
                        check(bool(m) == all(x["by"] == w for x in blocks(o)) or len(blocks(o)) > 1, f"{t}")
                    saw_all(w); continue
                root = o; k = 0      # undoing an undo is told by the edit it's all about: "brought back #15"
                while root["undoes"]: root = find(root["undoes"]); k += 1
                says = f"\n{'brought back' if k % 2 else 'undid'} #{root['n']}: "
                check(says in t, f"undoing #{o['n']} should say{says!r}: {t}")
                n = int(re.match(r"#(\d+)", t).group(1)); new = {f: v for f, v in o["was"].items()}
                ops.append({"n": n, "by": w, "was": {f: is_[f] for f in new}, "undoes": o["n"]}); is_.update(new)
            if i % 5 == 0:
                for f, v in is_.items():
                    said = d.call("look", me=who[0], at=[f])[1]; got = number(said); known[who[0]][f] = ops[-1]["n"] if ops else 0
                    if not check(abs(got - v) <= max(.06, abs(v) * .006), f"round {r} step {i}: {f} is {got}, should be {v}: {said[:120]}"): return
        print("   ", stats); d.stop()

def steps():
    """Only right all together, and what's left after one undo."""
    d = D(); a = d.comes(); d.edit(a, {"add": "clip", "to": "Bass", "name": "Two", "at": "3|1", "for": "2 bars", "loop": "1 bar"}); was = d.whole(a); two = d.call("look", me=a, at=["Bass/Two"])
    for s in [[{"set": {"Bass/Bass.at": "3|1"}}, {"set": {"Bass/Two.at": "1|1"}}], [{"set": {"Bass/Bass.at": "3|1", "Bass/Two.at": "1|1"}}],
              [{"set": {"Bass.name": "Low"}}, {"set": {"Low.level": -5}}, {"set": {"Low/Bass.name": "Riff"}}, {"notes": "Low/Riff", "are": "1|1 C2 1"}],
              [{"add": "clip", "to": "Tune", "name": "Tmp", "at": "65|1", "for": "1 bar", "notes": "1|1 C4 1"}, {"remove": "Tune/Tmp"}, {"set": {"Tune.level": -5}}],
              [{"set": {"Bass.level": -30}}, {"set": {"Bass.level": -31}}]]:
        ok, t = d.edit(a, *s)
        if not check(ok, f"{json.dumps(s)[:120]}: {t}"): continue
        print("   ", t.replace("\n", " / ")[:300]); ok, t = d.call("undo", me=a); check(ok, f"undo: {t}")
        check(d.whole(a) == was and d.call("look", me=a, at=["Bass/Two"]) == two, f"one undo didn't put it all back: {json.dumps(s)[:120]}")
    d.stop()

for part in PARTS or ["wrecks", "mistakes", "say", "seen", "steps", "together", "big"]:
    t = time.time(); print(part); globals()[part](); print(f"  {time.time() - t:.1f} s")
print("FAULTS:", len(fails)); sys.exit(bool(fails))
