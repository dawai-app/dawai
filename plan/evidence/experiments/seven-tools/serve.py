#!/usr/bin/env python3
"""Throwaway. Answers the seven tools:   DAWAI=folder ./serve.py <tool> '<json>'   |   ./serve.py tools
The clock moves on two beats with each call, and as long as `look` waits. STORY=grab: a person takes the knob halfway through a ramp."""
import fcntl, json, math, os, pickle, sys
from pathlib import Path
from dawai import *
HERE, HOME = Path(__file__).parent, Path(os.environ.get("DAWAI", "/tmp/dawai-try"))
SPEC = json.loads((HERE / "tools.json").read_text())
AGENTS = ["Juniper", "Marlow", "Sorrel", "Wren"]


def moment(s, when):
    c = s["clock"]
    m = re.fullmatch(r"bar (\d+)", str(when or "bar"))
    if m:
        due = (int(m[1]) - 1) * 4
        if due < c:
            raise No(f"Bar {m[1]} has passed. It's bar {int(c // 4) + 1} now.")
        return due
    if when in (None, "bar", "loop", "4 bars"):
        g = {"loop": 16, "4 bars": 16}.get(when, 4)
        return (int(c // g) + 1) * g
    if when in ("now", "beat"):
        return c if when == "now" else int(c) + 1
    raise No(f"'{when}' isn't a moment. Use now, beat, bar, 4 bars, loop, or bar 33.")


def heard(s, due):
    return "is heard now" if due <= s["clock"] else f"lands at bar {int(due // 4) + 1}" + (f", beat {int(due % 4) + 1}" if due % 4 else "") + f", in {number((due - s['clock']) * 60 / s['bpm'])} s"


def log(s, who, text, **more):
    s["n"] += 1
    s["log"].append({"n": s["n"], "who": who, "text": text, **more})
    return s["n"]


def shown_now(s, thing):
    i, _, k = thing.partition(".")
    for name, t in s["tracks"].items():
        for c in t["clips"]:
            if c["id"] == i:
                return detail(s, f"{name}/{i}")
        for n in every_node(t):
            if n["id"] == i:
                return node_text(n, f"{name}/{n['name']}", s)
    return f"{thing} is gone, or was changed"


def run_steps(s, steps, me, check=True):
    if not isinstance(steps, list) or not steps:
        raise No('"steps" is a list of changes, such as [{"set": {"bass.level": "-6 dB"}}].')
    said, touched = [], []
    s["who"] = me
    for i, st in enumerate(steps):
        try:
            if not isinstance(st, dict):
                raise No("A step is an object, such as {\"set\": {...}}.")
            one_step(s, st, said, touched.append)
        except No as e:
            raise No(f"Step {i + 1} of {len(steps)}: {e}\nNothing was changed.")
        except (AttributeError, TypeError, KeyError, ValueError) as e:
            raise No(f"Step {i + 1} of {len(steps)} isn't in a shape dawai knows ({type(e).__name__}: {e}).\nNothing was changed.")
    if check:
        for l in s["log"]:
            both = set(l.get("touched", [])) & set(touched)
            if both and l["who"] != me and l["n"] > s["seen"].get(me, 0):
                s["clash"] = l["n"]
                now = "\n\n".join(shown_now(s["now"], x) for x in sorted(both))
                raise No(f"{l['who']} changed the same thing since you looked: #{l['n']} {l['text']}\nThis is how it is now:\n{now}\nNothing was changed. Fit yours to it. Or send the same edit again to replace it.")
    return said, touched


def tried(s, name):
    if name not in s["tries"]:
        raise No(f"There's no try '{name}'. Yours: {', '.join(s['tries']) or 'none'}.")
    t = pickle.loads(pickle.dumps(s))
    for steps in s["tries"][name]:
        run_steps(t, steps, s.get("who", ""), False)
    return t


def edit(s, a, me):
    ways = [k for k in ("steps", "apply", "drop") if k in a]
    if len(ways) != 1:
        raise No('Give one of "steps", "apply" or "drop".')
    if "drop" in a:
        tried(s, a["drop"])
        del s["tries"][a["drop"]]
        return f"Threw away the try '{a['drop']}'."
    if "try" in a:
        t = tried(s, a["try"]) if a["try"] in s["tries"] else pickle.loads(pickle.dumps(s))
        said, _ = run_steps(t, a["steps"], me, False)
        s["tries"].setdefault(a["try"], []).append(a["steps"])
        return f"In your try '{a['try']}', which nobody else hears:\n" + "\n".join(said) + f"\nHear it with hear {{\"try\": \"{a['try']}\", \"against\": \"song\"}}. Put it in the song with edit {{\"apply\": \"{a['try']}\"}}."
    steps = a.get("steps") or [x for l in (tried(s, a["apply"]) and s["tries"][a["apply"]]) for x in l]
    due, before = moment(s, a.get("when")), snapshot(s)
    s["now"] = pickle.loads(pickle.dumps({k: v for k, v in s.items() if k != "now"}))
    said, touched = run_steps(s, steps, me)
    s["tries"].pop(a.get("apply"), None)
    n = log(s, me, (a["say"] + ". " if "say" in a else "") + "; ".join(x.split(". ")[0].split(", which")[0] for x in said)[:160], touched=touched, steps=steps, before=before, group=a.get("group"))
    s["waiting"].append([n, me, s["log"][-1]["text"], due])
    s.pop("now", None)
    return f"#{n} {heard(s, due)}.\n" + "\n".join(said)


def undo(s, a, me):
    if "group" in a:
        gone = [l for l in s["log"] if l.get("group") == a["group"] and l["who"] == me and not l.get("undone")]
    else:
        gone = [l for l in s["log"] if "steps" in l and l["who"] == me and not l.get("undone") and a.get("change", l["n"]) == l["n"]][-1:]
    if not gone:
        raise No(f"You have no change {('in the group ' + a['group']) if 'group' in a else '#' + str(a['change']) if 'change' in a else 'to undo'}. Yours: {', '.join('#' + str(l['n']) + ' ' + l['text'] for l in s['log'] if l['who'] == me and 'steps' in l)[-400:] or 'none'}.")
    things = {t for l in gone for t in l["touched"]}
    for l in s["log"]:
        if l["n"] > gone[0]["n"] and l not in gone and set(l.get("touched", [])) & things and l["who"] != me and not l.get("undone"):
            raise No(f"{l['who']} has changed the same thing since: #{l['n']} {l['text']}. Ask them, or make a new edit.")
    s.update(pickle.loads(pickle.dumps(gone[0]["before"])))
    for l in s["log"]:
        if l["n"] > gone[0]["n"] and l not in gone and "steps" in l and not l.get("undone"):
            run_steps(s, l["steps"], l["who"], False)
    for l in gone:
        l["undone"] = True
    n = log(s, me, f"undid {', '.join('#' + str(l['n']) for l in gone)}")
    return f"#{n} {heard(s, moment(s, a.get('when')))}. Undid {len(gone)} change{'s' * (len(gone) > 1)}: " + "; ".join(f"#{l['n']} {l['text']}" for l in gone)


def cue(s, a, me):
    out, due = [], moment(s, a.get("when"))
    for d in a["do"]:
        k = next((k for k in ("ramp", "play", "launch", "back", "stop_agents", "start", "solo", "unsolo", "cancel", "restart", "stop") if k in d), None)
        if not k:
            raise No(f"An action is one of: play, stop, launch, back, ramp, start, solo, unsolo, cancel, restart. This has none: {json.dumps(d)}")
        v = d[k]
        if k == "ramp":
            path = v + ".value" if v.lower() in [m.lower() for m in s["macros"]] else v
            n, key, spec_, path = setting(s, path)
            to = value(need(d, "to", HELP["ramp"]), *spec_[:3], None, path)
            over = length(need(d, "over", HELP["ramp"]))
            s["ramps"][v] = {"from": n["set"][key], "to": to, "unit": spec_[0], "start": due, "over": float(over), "by": me}
            out.append(f"{v} goes from {show(n['set'][key], spec_[0])} to {show(to, spec_[0])}, {'now' if due <= s['clock'] else 'from bar ' + str(int(due // 4) + 1)} to bar {int((due + over) // 4) + 1}. If a person takes the knob, it stays with them, and `look` tells you")
        elif k == "launch":
            if any(str(v).lower() == r.lower() for r in s["rows"]):
                c = [(t, x["name"]) for t, y in s["tracks"].items() for x in y["clips"] if (x["row"] or "").lower() == v.lower()]
                s["live"].update(c)
                out.append(f"launched {v}: {', '.join(t + '/' + x for t, x in c) or 'nothing is in it'}")
            else:
                t, _, c = find_clip(s, v)
                s["live"][t] = c["name"]
                out.append(f"launched {t}/{c['name']}")
        elif k in ("start", "stop") and v in s["players"]:
            s["players"][v]["on"] = k == "start"
            out.append(f"{'started' if k == 'start' else 'stopped'} the player {v}")
        elif k == "start":
            raise No(f"There's no player '{v}'. Players: {', '.join(s['players']) or 'none'}. To start the music, use {{\"play\": true}}.")
        elif k == "stop" and v is not True:
            t = track(s, v)[0]
            s["live"][t] = None
            out.append(f"stopped {t}, until something is launched on it or it goes back to the timeline")
        elif k == "back":
            for r in list(s["ramps"]) if v is True else [v]:
                s["ramps"].pop(r, None), s["held"].pop(r, None)
            if v is True:
                s["live"].clear()
            elif "." not in v and v.lower() not in [m.lower() for m in s["macros"]]:
                s["live"].pop(track(s, v)[0], None)
            out.append(f"{'everything is' if v is True else v + ' is'} back with the song")
        elif k == "stop_agents":
            theirs = [w for w in s["waiting"] if w[1] in s["people"]]
            on = [q for q, y in s["players"].items() if y.get("on")]
            for q in on:
                s["players"][q]["on"] = False
            for q, x in list(s["ramps"].items()):
                s["held"][q] = {"at": x.get("now", x["from"]), "unit": x["unit"], "who": me, "how": "The ramp was stopped"}
            out.append(f"cancelled {len(theirs)} waiting, stopped {len(on)} players and {len(s['ramps'])} ramps")
            s["ramps"], s["waiting"] = {}, [w for w in s["waiting"] if w not in theirs]
        elif k == "cancel":
            w = next((w for w in s["waiting"] if w[0] == v and w[1] == me), None)
            if not w:
                raise No(f"Nothing of yours numbered {v} is waiting. If it's been heard, use `undo`.")
            if any(l["n"] == v and "steps" in l for l in s["log"]):
                undo(s, {"change": v}, me)
            s["waiting"].remove(w)
            out.append(f"cancelled #{v}")
        else:
            if k == "play" and v is not True:
                s["clock"] = place(v)
                due = s["clock"]
            out.append(f"{k} {'' if v is True else 'from ' + v if k == 'play' else v}".strip())
    n = log(s, me, "; ".join(o.split(". ")[0] for o in out))
    s["waiting"].append([n, me, s["log"][-1]["text"], due])
    return f"#{n} {heard(s, due)}.\n" + "\n".join(out)


def sounding(s, what, span):
    """The notes heard on each track, over some bars or over what's playing."""
    res = {}
    what = [f"{k}/{c['name']}" for r_ in what for k, t in s["tracks"].items() for c in t["clips"] if c["row"] and c["row"].lower() == r_.lower()] if what and all(w.lower() in [q.lower() for q in s["rows"]] for w in what) else what
    for w in [track(s, w)[0] if "/" not in w and "@" not in w else w for w in what] if what else list(s["tracks"]):
        if "/" in w or "@" in w:
            k, t, c = find_clip(s, w)
            res[k] = (c["notes"], float(c["loop"]), rows_of(t))
            continue
        t, ns = s["tracks"][w], {}
        if span:
            for c in t["clips"]:
                if c["at"] is not None:
                    for (b, p), v in c["notes"].items():
                        x = c["at"] + b
                        while x < c["at"] + c["for"]:
                            if span[0] <= x < span[1]:
                                ns[(x - span[0], p)] = v
                            x += c["loop"]
            res[w] = (ns, span[1] - span[0], rows_of(t))
        else:
            res[w] = (played(s, w, int(s["clock"] // 16) * 16, 16), 16, rows_of(t))
    return res


def numbers(s, what, span):
    r = sounding(s, what, span)
    out, kick = {}, {b for ns, _, rows in r.values() for b, p in ns if rows.get("kick") == p}
    for k, (ns, long, rows) in r.items():
        lvl = strip(s["tracks"][k])["level"]
        if strip(s["tracks"][k])["muted"] == "on":
            out[k] = "silent: it's muted"
            continue
        if ns:
            out[k + " loudness"] = f"{-22 + lvl + min(len(ns) / long, 4):.1f} LUFS"
            out[k + " brightness"] = f"{bright(s, k)[0]:.0f} Hz"
        out[k + " notes"] = f"{len(ns)}" + ("" if rows else f", {pitch_name(min(p for _, p in ns))} to {pitch_name(max(p for _, p in ns))}") if ns else "silent: nothing plays here"
        if kick and not rows and ns and min(p for _, p in ns) < 48:
            out[f"{k} notes on a kick"] = f"{sum(b in kick for b, _ in ns)} of {len(ns)}"
    loud = sum(10 ** (float(v.split()[0]) / 10) for k, v in out.items() if k.endswith("loudness"))
    out["together"] = f"{10 * math.log10(loud):.1f} LUFS, peak {10 * math.log10(loud) + 12:.1f} dBTP" + (", clipping" if 10 * math.log10(loud) + 12 > 0 else ", no clipping") if loud else "silent"
    if span and not loud:
        out["why"] = "there are no clips on the timeline in these bars. What's playing now comes from the grid: leave \"bars\" out to hear it"
    return out


def bright(s, k):
    """The cutoff at rest and at its highest, with whatever moves it now."""
    n = next((n for n in every_node(s["tracks"][k]) if n["is"] == "filter"), None)
    if not n:
        return 6000, 6000, None
    rest, top, who = n["set"]["cutoff"], n["set"]["cutoff"], None
    live = s["ramps"].get(f"{k}/{n['name']}.cutoff") or s["ramps"].get(f"{k.lower()}/{n['name'].lower()}.cutoff")
    rest = top = live["now"] if live and "now" in live else rest
    for a, by in n["moved"].get("cutoff", []):
        m = next((x for q, x in s["macros"].items() if q == a), None)
        up = 2 ** (float(by.split()[0]) / 12)
        if m:
            rest, top = rest * up ** (now_value(s, a, m["set"]["value"]) / 100), top * up ** (now_value(s, a, m["set"]["value"]) / 100)
        else:
            c = next((x for x in every_node(s["tracks"][k]) if x["name"] == a), None)
            top, who = top * up ** (c["set"]["depth"] / 100), c
    return min(rest, 20000), min(top, 20000), who


def now_value(s, name, stored):
    """A macro's knob now: held or ramping, with what other macros add."""
    for held in (s["ramps"], s["held"]):
        for q, x in held.items():
            if q.lower().removesuffix(".value") == name.lower():
                stored = x.get("now", x.get("at", stored))
    m = next((x for q, x in s["macros"].items() if q.lower() == name.lower()), None)
    for a, by in (m["moved"].get("value", []) if m else []):
        stored += float(by.split()[0]) * now_value(s, a, s["macros"][a]["set"]["value"]) / 100
    return max(0, min(100, stored)) if m else stored


def hear(s, a, me):
    here = tried(s, a["try"]) if "try" in a else s
    if "note" in a and "against" in a:
        new, old = (hear(s, {k: v for k, v in a.items() if k not in drop}, me).splitlines() for drop in (("against",), ("against", "try")))
        return "\n".join(x + " (same)" if x in old else f"{x}   was: {old[i] if i < len(old) else 'nothing'}" for i, x in enumerate(new))
    if "note" in a:
        if len(a.get("what", [])) != 1:
            raise No('One note needs one track: {"what": ["lead"], "note": "C2 2 v100"}.')
        k, t = track(here, a["what"][0])
        (b, p), (l, v) = next(iter(notes("1|1 " + a["note"], rows_of(t)).items()))
        box = next((n for n in t["nodes"] if n["is"] == "notes" and n["inside"]), None)
        if not box:
            return f"{k}: silent. It has no Notes box with nodes inside, so nothing plays a note."
        low, top, who = bright(here, k)
        e, extra = who and who["set"], ""
        if e and who["is"] == "envelope":
            extra = f"\nbrightness: {low:.0f} Hz as it starts, {top:.0f} Hz at {number(e['attack'])} ms, {low * (top / low) ** (e['sustain'] / 100):.0f} Hz once it settles, {low:.0f} Hz after it's let go"
        else:
            extra = f"\nbrightness: {low:.0f} Hz all through"
        entries = [(x["set"]["samples"]) for x in every_node(t) if x["is"] == "sampler"]
        sample = next((q for es in entries for q in es if q["lowest"] <= p <= q["highest"]), None)
        if entries and any(entries) and not sample:
            return f"{k}, {pitch_name(p)}: silent. No recording is set for that note. There are ones for {', '.join(pitch_name(int(q['lowest'])) for q in entries[0])}."
        extra += f"\nplays the recording {sample['sample']}" if sample else ""
        return f"{k}, {pitch_name(p)} for {number(float(l))} beats:\npeak -8.4 dBTP; loudest at {number(box['set']['attack'])} ms; {number(box['set']['release'])} ms of tail after the note ends" + ("" if sample else f"\nstrongest at {440 * 2 ** ((p - 69) / 12):.1f} Hz ({pitch_name(p)})") + extra
    span = bars(a["bars"]) if "bars" in a else None
    now, old = numbers(here, a.get("what"), span), None
    title = (f"Try '{a['try']}', " if "try" in a else "") + (f"bars {a['bars']}" if span else f"{', '.join(a['what'])}, once round" if a.get("what") and any("/" in w or w.lower() in [q.lower() for q in s["rows"]] for w in a["what"]) else "what's playing now, for 4 bars")
    if "against" in a:
        o = s
        if str(a["against"]) != "song":
            l = next((l for l in s["log"] if str(l["n"]) == str(a["against"]).lstrip("#") and "before" in l), None)
            if not l:
                raise No("\"against\" is \"song\", or the number of a change to the song.")
            o = {**s, **l["before"]}
        old = numbers(o, a.get("what"), span)
    return title + ":\n" + "\n".join(f"{k}: " + (f"{old.get(k, 'not there')} → {v}" if old and old.get(k) != v else v + (" (same)" if old else "")) for k, v in now.items())


def look(s, a, me):
    s2 = tried(s, a["try"]) if "try" in a else s
    if "at" in a:
        s["seen"][me] = s["n"]
        return "\n\n".join(detail(s2, x) for x in a["at"])
    new = [l for l in s["log"] if l["n"] > s["seen"].get(me, 0) and l["who"] != me] if me in s["seen"] else []
    s["seen"][me] = s["n"]
    out = [f"{s2['bpm']:g} bpm, {s2['key']}, 4/4. Playing, bar {int(s['clock'] // 4) + 1}, beat {int(s['clock'] % 4) + 1}.  Here: Robin (person), {', '.join(s['people'])}"]
    if new:
        out.append("Changed by others since you looked:\n" + "\n".join(f"  #{l['n']} {l['who']}: {l['text']}" for l in new))
    out.append("Sections: " + ", ".join(f"{n} bar {x // 4 + 1}" for n, x in s2["sections"]) + ".  Rows: " + ", ".join(s2["rows"]))
    for k, t in s2["tracks"].items():
        out.append(f"{k} ({t['id']}): {chain(t)}, level {show(strip(t)['level'], 'Level')}{', muted' if strip(t)['muted'] == 'on' else ''}. " + (f"Playing {s2['live'][k]} from the grid" if s2["live"].get(k) else "Stopped" if k in s2["live"] else "Following the timeline"))
        for c in t["clips"]:
            out.append(f"  {k}/{c['name']}, loop {length_of(c['loop'])}, {len(c['notes'])} notes, " + (c["row"] if c["row"] else "at " + span_of(c)))
    out.append("Macros: " + ", ".join(f"{m} {live(s, m, n['set']['value'], 'Percent')}" for m, n in s2["macros"].items()))
    for r, x in s["ramps"].items():
        out.append(f"Ramp: {r} at {show(x['now'], x['unit']) if 'now' in x else 'the start'}, going to {show(x['to'], x['unit'])} by bar {int((x['start'] + x['over']) // 4) + 1} ({x['by']})")
    for r, x in s["held"].items():
        out.append(f"Held: {r} at {show(x['at'], x['unit'])}. {x['how']}")
    if s2["players"]:
        out.append("Players: " + ", ".join(f"{k} on {p['to']}, {'running' if p.get('on') else 'stopped'}" for k, p in s2["players"].items()))
    if s2["samples"]:
        out.append("Samples: " + ", ".join(s2["samples"]))
    if s["waiting"]:
        out.append("Waiting: " + "; ".join(f"#{n} {w} \"{t}\" at bar {int(d // 4) + 1}" for n, w, t, d in s["waiting"]))
    return "\n".join(out)


def detail(s, x):
    if x == "log":
        return "\n".join(f"#{l['n']} {l['who']}: {l['text']}" + (" (undone)" if l.get("undone") else "") for l in s["log"][-20:]) or "Nothing yet."
    if x == "macros" or x.lower() in [m.lower() for m in s["macros"]]:
        uses = [(a, b, k + "/" + n["name"] + "." + p) for k, t in s["tracks"].items() for n in every_node(t) for p, m in n["moved"].items() for a, b in m] + [(a, b, m + ".value") for m, n in s["macros"].items() for q in n["moved"].values() for a, b in q]
        return "\n".join(f"{m} ({n['id']}) {live(s, m, n['set']['value'], 'Percent')}: moves " + (", ".join(f"{p} {b}" for a, b, p in uses if a == m) or "nothing yet") for m, n in s["macros"].items())
    if x == "players" or x.lower() in [q.lower() for q in s["players"]]:
        out = []
        for q, y in s["players"].items():
            if x == "players" or x.lower() == q.lower():
                on = [k for k in s["tracks"] if y.get("on") and (y["to"] == "song" or track(s, y["to"].split("/")[0])[0] == k)]
                out.append(f"{q} on {y['to']}, by {y['by']}, {'running' if y.get('on') else 'stopped'}" + (f"\n{y['code']}" if x != "players" else ""))
                for k in [k for k in on if y["to"] != "song" or live_clip(s, k)]:
                    c = live_clip(s, k)
                    size = 16 if y["to"] == "song" else c["loop"] if c else 16
                    ns = played(s, k, int(s["clock"] // size) * size, size)
                    out.append(f"  {k} in loop {int(s['clock'] // size) + 1}: {len(ns)} notes" + ("" if x == "players" or not ns else "\n" + write(ns, rows_of(s["tracks"][k]))))
        return "\n".join(out) or "None."
    if x in ("samples", "waiting"):
        return "\n".join(f"{k}: {json.dumps(v)}" for k, v in (s[x].items() if x != "waiting" else [(w[0], w[1:]) for w in s[x]])) or "None."
    if "." in x:
        n, k, d, x = setting(s, x)
        return f"{x}: {live(s, x.removesuffix('.value'), n['set'][k], d[0])}" + (f", moved by {', '.join(a + ' ' + b for a, b in n['moved'][k])}" if n["moved"].get(k) else "")
    if "/" in x or "@" in x:
        try:
            k, t, c = find_clip(s, x)
            return f"{k}/{c['name']} ({c['id']}), loop {length_of(c['loop'])}, {c['row'] or 'at ' + span_of(c)}\n" + write(c["notes"], rows_of(t))
        except No as e:
            if "@" in x:
                raise
            try:
                return node_text(find_node(s, x)[1], x, s)
            except No as f:
                raise No(f"{f} {e}")
    if re.fullmatch(r"n\d+", x):
        return node_text(find_node(s, x)[1], x, s)
    k, t = track(s, x)
    return f"{k} ({t['id']}): level {show(strip(t)['level'], 'Level')}, pan {show(strip(t)['pan'], 'Percent')}, mute {strip(t)['muted']}\n" + "\n".join(node_text(n, k + "/" + n["name"], s) for n in every_node(t)) + "\nClips: " + (", ".join(c["name"] for c in t["clips"]) or "none") + (f"\nRows: {', '.join(r + ' ' + pitch_name(p) for r, p in rows_of(t).items())}" if rows_of(t) else "")


def strip(t):
    return t.get("strip", {"set": {"level": 0.0, "pan": 0.0, "muted": "off"}})["set"]


def chain(t):
    """What the sound goes through, then what moves what."""
    sound = lambda ns: " → ".join(n["name"] + (f"[{sound(n['inside'])}]" if n["inside"] else "") for n in ns if n["is"] not in ("lfo", "envelope", "macro"))
    moves = [f"{a} moves {n['name']}.{q}" for n in every_node(t) for q, m in n["moved"].items() for a, _ in m]
    idle = [n["name"] for n in every_node(t) if n["is"] in ("lfo", "envelope") and not any(x.startswith(n["name"] + " ") for x in moves)]
    return (sound(t["nodes"]) or "no nodes") + (f" ({', '.join(moves)})" if moves else "") + (f" ({', '.join(idle)} moves nothing yet)" if idle else "")


def live(s, name, stored, unit):
    """What a setting is now, and what the song has stored if that's different."""
    now = now_value(s, name, stored)
    if now == stored:
        return show(stored, unit)
    held = next((x for q, x in s["held"].items() if q.lower() == name.lower()), None)
    ramp = any(q.lower() == name.lower() for q in s["ramps"])
    m = next((x for q, x in s["macros"].items() if q.lower() == name.lower()), None)
    return f"{show(round(now, 1), unit)} now ({'held by ' + held['who'] if held else 'on a ramp' if ramp else 'moved by ' + ', '.join(a for a, _ in m['moved']['value'])}; {show(stored, unit)} in the song)"


def node_text(n, path, s=None):
    d = NODES[n["is"]][2]
    return f"{path} ({n['id']}), {n['is']}: " + ", ".join(f"{k} {json.dumps(v) if isinstance(v, list) else live(s, path + '.' + k, v, d[k][0]) if s else show(v, d[k][0])}" + "".join(f" [{a} {b}]" for a, b in n["moved"].get(k, [])) for k, v in n["set"].items() if k in d)


def find(s, a):
    out, kind = [], a.get("kind")
    for q in a["for"]:
        words, hits = [w.rstrip("s") for w in re.findall(r"[a-z]+", q.lower()) if len(w) > 2 and w not in ("how", "the", "and", "for", "make", "with", "does", "work", "what", "from", "can")], []
        if q.lower() in NODES:
            about, takes, d = NODES[q.lower()]
            hits.append(f"node {q.lower()}: {about}\n  " + "\n  ".join(f"{k}: " + (f"a list of {{{', '.join(p[1])}}}" if p[0] == "List" else ", ".join(p[1]) + f" (starts {p[3]})" if isinstance(p[1], list) else f"{spec(*p[:3])} (starts {show(p[3], p[0])})") for k, p in d.items()))
        else:
            pool = [("sound", k, v[0]) for k, v in SOUNDS.items()] + [("node", k, v[0] + ". Settings: " + ", ".join(v[2])) for k, v in NODES.items()] + [("note tool", k, v) for k, v in TOOLS.items()] + [("help", k, v) for k, v in HELP.items()] + [("sample", k, v) for k, v in s["samples"].items()]
            scored = sorted(((sum((w in n.lower()) * 3 + (w in t.lower()) for w in words), k, n, t) for k, n, t in pool if not kind or k == kind), key=lambda x: -x[0])
            hits = [f"{k} {n}: {t}" for sc, k, n, t in scored if sc and sc >= scored[0][0] / 2][:5]
        out.append(f"{q}:\n" + ("\n".join(hits) or f"Nothing. Sounds: {', '.join(SOUNDS)}. Nodes: {', '.join(NODES)}. Help: {', '.join(HELP)}."))
    return "\n\n".join(out)


def project(s, a, me):
    if a["do"] in ("open", "new") and not a.get("anyway"):
        raise No("Robin is here, playing this song. Opening another closes it for them. Ask them first, then say \"anyway\": true.")
    if a["do"] == "export":
        span = bars(a["bars"]) if "bars" in a else (0, 10 ** 9)
        full = [(max(c["at"], span[0]), min(c["at"] + c["for"], span[1])) for t in s["tracks"].values() for c in t["clips"] if c["at"] is not None and c["at"] < span[1] and span[0] < c["at"] + c["for"]]
        end = max((b for _, b in full), default=0)
        if not end:
            raise No("There's nothing on the timeline to export. What's playing comes from the grid: put it in the song first with edit {\"keep\": \"last 8 bars\"}.")
        quiet = [b for b in range(int(span[0] // 4), int(end // 4)) if not any(x < b * 4 + 4 and b * 4 < y for x, y in full)]
        return f"Exported ~/Music/dawai/{a.get('name', 'Night Bus')}.wav: bars {int(span[0] // 4) + 1}-{int(end // 4)}, {number(float(end - span[0]) * 60 / s['bpm'])} s, 24-bit, 48 kHz." + (f" Bars {quiet[0] + 1}-{quiet[-1] + 1} are silent: there are no clips there." if quiet else "") + " Launched clips and players aren't in it, only what's on the timeline."
    return "Night Bus (open), Old Idea" if a["do"] == "list" else f"Done: {a['do']} {a.get('name', '')}"


def pass_time(s, beats):
    s["clock"] += beats
    s["waiting"] = [w for w in s["waiting"] if w[3] > s["clock"]]
    for r, x in list(s["ramps"].items()):
        f = max(0, min(1, (s["clock"] - x["start"]) / x["over"]))
        if f == 1 and os.environ.get("STORY") != "grab":
            s["held"][r] = {"at": x["to"], "unit": x["unit"], "who": x["by"], "how": f"{x['by']}'s ramp got there at bar {int((x['start'] + x['over']) // 4) + 1}"}
            log(s, "dawai", f"{x['by']}'s ramp of {r} got to {show(x['to'], x['unit'])}")
            del s["ramps"][r]
            continue
        x["now"] = x["from"] + (x["to"] - x["from"]) * f
        if os.environ.get("STORY") == "grab" and f >= 0.5 and r not in s["held"]:
            at_, bar = x["from"] + (x["to"] - x["from"]) * 0.5, int((x["start"] + x["over"] / 2) // 4) + 1
            s["held"][r] = {"at": at_ - (x["to"] - x["from"]) * 0.1, "unit": x["unit"], "who": "Robin", "how": f"Robin took it at bar {bar}, when {x['by']}'s ramp had reached {show(at_, x['unit'])}"}
            log(s, "Robin", f"took {r} at bar {bar}, when {x['by']}'s ramp had reached {show(at_, x['unit'])}. The ramp ended there, and Robin has it at {show(s['held'][r]['at'], x['unit'])}")
            del s["ramps"][r]


def answer(s, tool, a):
    spec_ = next((t for t in SPEC["tools"] if t["name"] == tool), None)
    if not spec_:
        raise No(f"There's no tool '{tool}'. Tools: {', '.join(t['name'] for t in SPEC['tools'])}.")
    props = spec_["inputSchema"]["properties"]
    for k, v in a.items():
        if k not in props:
            raise No(f"`{tool}` doesn't take \"{k}\". It takes: {', '.join(props)}.")
        want = {"array": list, "string": str, "integer": int, "boolean": bool}.get(props[k].get("type"))
        if want and not isinstance(v, want):
            raise No(f"\"{k}\" is a {props[k]['type']}" + (f": [{json.dumps(v)}]" if want is list else "") + ".")
    miss = [k for k in spec_["inputSchema"].get("required", []) if k not in a and k != "me"]
    if miss:
        raise No(f"`{tool}` needs \"{miss[0]}\".")
    me, hello = a.get("me"), ""
    last = s.setdefault("heard", {})
    if tool == "look" and not me:
        me = next(n for n in AGENTS if n not in s["people"])
        hello = f"You are {me}. Pass \"me\": \"{me}\" in every call.\n"
    elif tool == "look" and me not in s["people"]:
        hello = f"You are {me}, a new name here. Pass it in every call.\n"
    elif tool == "look" and "at" not in a and me not in s.setdefault("met", []) and s["clock"] - last.get(me, -9999) < 1200:
        hello = f"{me} was here {number((s['clock'] - last[me]) * 60 / s['bpm'])} s ago. If that wasn't you, call look without \"me\" to get your own name.\n"
    if tool == "look" and me not in s["people"]:
        s["people"].append(me)
        s["met"] = s.get("met", []) + [me]
    if tool != "find" and me not in s["people"]:
        raise No("Say who you are: \"me\" is the name your first `look` gave you. Call look {} now if you haven't.")
    if me:
        last[me] = s["clock"]
    pass_time(s, max(2, min(a.get("wait", 0), 50) * s["bpm"] / 60))
    s["who"] = me
    if tool == "find":
        return find(s, a)
    if "wait" in a:
        news = [l for l in s["log"] if l["n"] > s["seen"].get(me, 0) and l["who"] != me]
        hello += f"Waited {number(a['wait'])} s. {'Something changed.' if news else 'Nobody changed anything.'}\n"
        if news and "at" in a:
            hello += "\n".join(f"  #{l['n']} {l['who']}: {l['text']}" for l in news) + "\n"
    return hello + {"look": look, "edit": edit, "cue": cue, "hear": hear, "undo": undo, "project": project}[tool](s, a, me)


if __name__ == "__main__":
    if sys.argv[1:] == ["tools"]:
        print(SPEC["instructions"])
        for t in SPEC["tools"]:
            print(f"\n## {t['name']}\n{t['description']}\nTakes: {json.dumps(t['inputSchema'])}")
        sys.exit()
    HOME.mkdir(parents=True, exist_ok=True)
    f = HOME / "state"
    lock = open(HOME / "lock", "w")
    fcntl.flock(lock, fcntl.LOCK_EX)
    s = pickle.loads(f.read_bytes()) if f.exists() else new_song()
    back = pickle.dumps(s)
    raw = sys.argv[2] if len(sys.argv) > 2 else "{}"
    try:
        said, ok = answer(s, sys.argv[1], json.loads(raw)), True
    except (No, json.JSONDecodeError) as e:
        clash, who, said, ok = s.pop("clash", None), s.get("who"), str(e), False
        s = pickle.loads(back)
        if clash:
            s["seen"][who] = clash
    f.write_bytes(pickle.dumps(s))
    with open(HOME / "calls.jsonl", "a") as out:
        out.write(json.dumps({"tool": sys.argv[1], "asked": raw, "ok": ok, "said": said}, ensure_ascii=False) + "\n")
    print(said if ok else "ERROR: " + said)
