#!/usr/bin/env python3
"""Throwaway. A pretend dawai, to try the seven tools on. It keeps a small song and makes no sound: what `hear` says
about notes is worked out, and the rest is made up.   DAWAI=folder ./dawai.py <tool> '<json>'   ./dawai.py tools"""
import json, os, pickle, re, sys
from pathlib import Path
from words import *

P = lambda *a: a
NODES = {
    "notes": ("holds nodes, and runs them once for each note", "", {"voices": P("Count", 1, 64, 8), "play": P("Choice", ["poly", "mono", "legato"], 0, "poly"), "glide": P("Ms", 0, 5000, 0), "lowest": P("Pitch", 0, 127, 0), "highest": P("Pitch", 0, 127, 127), "until": P("Choice", ["let go", "the end"], 0, "let go"), "velocity": P("Percent", 0, 100, 100), "attack": P("Ms", 0.1, 10000, 2), "decay": P("Ms", 1, 20000, 300), "sustain": P("Percent", 0, 100, 100), "release": P("Ms", 1, 20000, 20), "rows": P("List", {"name": P("Text", 0, 0, ""), "note": P("Pitch", 0, 127, 36), "choke": P("Count", 0, 16, 0)})}),
    "saw": ("a bright, buzzing tone at the pitch of the note", "sound", {"tune": P("Semitones", -48, 48, 0), "level": P("Level", -60, 6, -6)}),
    "sine": ("a pure tone at the pitch of the note", "sound", {"tune": P("Semitones", -48, 48, 0), "level": P("Level", -60, 6, -6)}),
    "sampler": ("plays recordings at the pitch of the note", "sound", {"tune": P("Semitones", -48, 48, 0), "start": P("Percent", 0, 100, 0), "level": P("Level", -60, 12, 0), "samples": P("List", {"sample": P("Sample", 0, 0, ""), "lowest": P("Pitch", 0, 127, 0), "highest": P("Pitch", 0, 127, 127), "follow": P("Switch", ["off", "on"], 0, "on"), "trim": P("Db", -24, 24, 0)})}),
    "filter": ("takes away the highs or the lows, and can ring at the edge", "sound", {"kind": P("Choice", ["low", "band", "high"], 0, "low"), "cutoff": P("Hz", 20, 20000, 1000), "resonance": P("Percent", 0, 100, 10)}),
    "drive": ("pushes the sound until it distorts", "sound", {"amount": P("Db", 0, 36, 6)}),
    "phaser": ("a slow, sweeping swirl", "sound", {"centre": P("Hz", 100, 8000, 800), "depth": P("Percent", 0, 100, 50), "feedback": P("Percent", 0, 95, 30)}),
    "echo": ("repeats the sound in time with the song", "sound", {"time": P("Beats", 0.0625, 4, 0.75), "repeats": P("Percent", 0, 100, 40), "mix": P("Percent", 0, 100, 30)}),
    "compressor": ("turns the sound down when it, or its trigger, gets loud", "sound trigger", {"threshold": P("Db", -60, 0, -18), "ratio": P("Ratio", 1, 20, 4), "attack": P("Ms", 0.1, 200, 10), "release": P("Ms", 5, 2000, 120), "makeup": P("Db", 0, 24, 0)}),
    "stutter": ("while it's held, repeats the last slice of sound", "sound", {"hold": P("Switch", ["off", "on"], 0, "off"), "slice": P("Beats", 0.03125, 4, 0.25), "fade": P("Percent", 0, 100, 0)}),
    "envelope": ("control: rises and falls with each note", "", {"attack": P("Ms", 0.1, 10000, 5), "decay": P("Ms", 1, 20000, 300), "sustain": P("Percent", 0, 100, 0), "release": P("Ms", 1, 20000, 200), "depth": P("Percent", 0, 100, 100)}),
    "lfo": ("control: moves a setting up and down in a repeating shape", "", {"shape": P("Choice", ["sine", "triangle", "saw", "square"], 0, "sine"), "cycle": P("Beats", 0.0625, 64, 4), "start": P("Percent", 0, 100, 0), "depth": P("Percent", 0, 100, 100)}),
    "macro": ("control: one knob that can move anything", "", {"value": P("Percent", 0, 100, 0)}),
    "level": ("on every track", "sound", {"level": P("Level", -60, 12, 0), "pan": P("Percent", -100, 100, 0)}),
    "mute": ("on every track", "sound", {"muted": P("Switch", ["off", "on"], 0, "off")}),
    "feed": ("a level, for sending a track to another", "sound", {"level": P("Level", -60, 12, -12)}),
}
SOUNDS = {"mono bass": ("instrument. A deep saw bass, one note at a time", [("notes", {"play": "mono", "voices": 1}, [("saw", {}), ("filter", {"cutoff": 600.0})])]), "soft pad": ("instrument. Slow, wide chords", [("notes", {"attack": 400.0, "release": 900.0}, [("saw", {}), ("filter", {"cutoff": 1500.0})])]), "bell pair": ("instrument. Two sines, like glass", [("notes", {"until": "the end"}, [("sine", {}), ("sine", {"tune": 19.0})])]),
    "small drum kit": ("instrument with rows kick, snare, closed hat, open hat, clap", [("notes", {"until": "the end", "rows": [{"name": "kick", "note": 36, "choke": 0}, {"name": "snare", "note": 38, "choke": 0}, {"name": "closed hat", "note": 42, "choke": 1}, {"name": "open hat", "note": 46, "choke": 1}, {"name": "clap", "note": 39, "choke": 0}]}, [("sampler", {})])]), "dub echo": ("effect. An echo that gets duller", [("echo", {"repeats": 65.0})])}
TOOLS = {"swing": "amount 50 to 75 %. Delays every second sixteenth", "humanise": "amount 0 to 100 %. Small changes in timing and velocity", "transpose": "amount in semitones", "octave up": "", "octave down": "", "reverse": "", "snap": "amount, a grid in beats such as 0.25"}
HELP = {"drum kit": "To make a drum kit from samples: add each sample, add an empty track, then add one Notes box with a sampler inside.\n{\"add\": \"node\", \"is\": \"notes\", \"name\": \"kit\", \"to\": \"drums\", \"set\": {\"until\": \"the end\", \"rows\": [{\"name\": \"kick\", \"note\": \"C2\"}]}, \"inside\": [{\"is\": \"sampler\", \"set\": {\"samples\": [{\"sample\": \"thud\", \"lowest\": \"C2\", \"highest\": \"C2\", \"follow\": \"off\"}]}}]}\nRows give the names used in notes and grids. Rows with the same choke number cut each other off.",
    "player": "A player is a small piece of code that dawai runs before each loop. What it returns plays instead of the clip's own notes, and the clip isn't changed.\n{\"add\": \"player\", \"name\": \"hat variations\", \"to\": \"hats/Sixteens\", \"code\": \"function loop({n, random, notes}) { return notes.filter(x => random() > 0.2) }\"}\nIt's given n (which loop), random() (the same each time for the same loop), notes (the clip's, each {at, pitch, length, velocity} in beats), key, bars, and tracks (every other track's notes for this loop, by name). It can return notes, or {\"set\": {\"filter.cutoff\": \"400 Hz\"}}. With \"to\": \"song\" it's run every 4 bars and returns {\"bass\": notes, \"hats\": notes}. Start and stop it with `cue`.",
    "ramp": "cue {\"ramp\": \"energy\", \"to\": \"90 %\", \"over\": \"16 bars\"}. If a person takes the knob, the ramp ends there and the knob stays with them. {\"back\": \"energy\"} gives it back to the song.",
    "instrument": "An instrument is a Notes box with nodes inside, in order: {\"add\": \"node\", \"is\": \"notes\", \"name\": \"voice\", \"to\": \"lead\", \"set\": {\"release\": \"200 ms\"}, \"inside\": [{\"is\": \"saw\"}, {\"is\": \"filter\", \"set\": {\"cutoff\": \"900 Hz\"}}, {\"is\": \"envelope\"}]}. Then connect: {\"connect\": \"lead/envelope\", \"to\": \"lead/filter.cutoff\", \"by\": \"+24 st\"}. Hear one note with hear {\"what\": [\"lead\"], \"note\": \"A3 2\"}.",
    "group": "Give several edits the same \"group\" and they undo as one: undo {\"group\": \"...\"}.", "keep": "edit {\"keep\": \"last 8 bars\", \"at\": \"33|1\"} or {\"keep\": \"bars 17-24\"} copies what was heard, launches, ramps and players included, onto the timeline.", "row": "{\"add\": \"row\", \"name\": \"Verse\"}. A row holds one clip for each track.", "section": "{\"add\": \"section\", \"name\": \"Drop\", \"at\": \"33|1\"}", "tempo": "{\"add\": \"tempo\", \"at\": \"33|1\", \"bpm\": 128, \"then\": \"hold\"}. The first one is changed with {\"set\": {\"song.tempo\": 124}}.", "signature": "{\"add\": \"signature\", \"at\": \"33|1\", \"is\": \"7/8\"}"}


def new_song():
    s = {"n": 411, "id": 60, "bpm": 122, "key": "F minor", "tracks": {}, "macros": {}, "samples": {}, "players": {}, "rows": ["Row 1", "Row 2"], "sections": [["Intro", 0], ["Build", 32], ["Drop", 64]], "log": [], "waiting": [], "clock": 20 * 4 + 2, "seen": {}, "undo": {}, "tries": {}, "live": {}, "held": {}, "ramps": {}, "people": [], "calls": 0}
    for name, sound, row, text in [("Drums", "small drum kit", "Row 1", "kick |x...x...x...x...|\nsnare |....x.......x...|\nclosed hat |..x...x...x...x.|"), ("Bass", "mono bass", "Row 1", "1|1 Ab1 .5 v100\n1|2.5 Ab1 .5 v90\n1|3 C2 .5 v96\n1|4 Eb2 .5 v96"), ("Chords", "soft pad", "Row 1", "1|1 Ab3 3.5 v80\n1|1 C4 3.5 v80\n1|1 Eb4 3.5 v80")]:
        t = s["tracks"][name] = {"id": fresh(s, "t"), "nodes": [], "clips": [], "to": "main"}
        for n in SOUNDS[sound][1]:
            build(s, t, n[0], n[1], n[2] if len(n) > 2 else [])
        t["clips"].append({"id": fresh(s, "c"), "name": "Loop", "loop": 4, "row": row, "at": None, "for": None, "notes": notes(text, rows_of(t))})
    s["tracks"]["Reverb"] = {"id": fresh(s, "t"), "nodes": [], "clips": [], "to": "main"}
    build(s, s["tracks"]["Bass"], "compressor", {}, [])
    for m, v in (("Energy", 35.0), ("Dirt", 20.0)):
        s["macros"][m] = {"id": fresh(s, "n"), "is": "macro", "name": m, "set": {"value": v}, "moved": {}, "inside": []}
    find_node(s, "bass/filter")[1]["moved"]["cutoff"] = [["Dirt", "+18 st"]]
    s["macros"]["Dirt"]["moved"]["value"] = [["Energy", "+45 %"]]
    s["live"] = {k: "Loop" for k in ("Drums", "Bass", "Chords")}
    return s


def fresh(s, k):
    s["id"] += 1
    return f"{k}{s['id']}"


def build(s, t, kind, settings, inside, name=None, into=None, after=None):
    where = into["inside"] if into else t["nodes"]
    base = name or kind
    used = {n["name"].lower() for n in every_node(t)}
    label, k = base, 2
    while label.lower() in used:
        label, k = f"{base} {k}", k + 1
    n = {"id": fresh(s, "n"), "is": kind, "name": label, "set": {**{x: ([] if p[0] == "List" else p[3]) for x, p in NODES[kind][2].items()}, **settings}, "moved": {}, "inside": []}
    where.insert(len(where) if after is None else where.index(after) + 1, n)
    for i in inside:
        build(s, t, i[0], i[1], [], into=n)
    return n


def every_node(t):
    return [x for n in t["nodes"] for x in [n, *n["inside"]]]


def rows_of(t):
    return {r["name"].lower(): int(r["note"]) for n in every_node(t) for r in n["set"].get("rows", [])}


def track(s, name):
    for k, t in s["tracks"].items():
        if name.lower() in (k.lower(), t["id"]):
            return k, t
    raise No(f"There's no track '{name}'. Tracks: {', '.join(s['tracks'])}.")


def find_node(s, path):
    if "/" not in path:
        for m, n in s["macros"].items():
            if path.lower() in (m.lower(), n["id"]):
                return None, n
        for t in s["tracks"].values():
            for n in every_node(t):
                if n["id"] == path:
                    return t, n
        raise No(f"There's no macro or node '{path}'. Macros: {', '.join(s['macros']) or 'none'}. A node on a track is written track/node, such as bass/filter.")
    a, b = path.split("/", 1)
    k, t = track(s, a)
    hits = [n for n in every_node(t) if b.lower().split("/")[-1] in (n["name"].lower(), n["id"])] or [n for n in every_node(t) if n["is"] == b.lower()]
    if len(hits) == 1:
        return t, hits[0]
    raise No(f"{k} has {'no' if not hits else len(hits)} '{b}'. It has: {', '.join(n['name'] + ' (' + n['id'] + ')' for n in every_node(t)) or 'no nodes'}.")


def find_clip(s, path):
    m = re.fullmatch(r"([^/@]+)(?:/(.+)|@(\d+))", path)
    if not m:
        raise No(f"'{path}' isn't a clip. Write track/clip, such as bass/Answer, or bass@17 for the timeline clip at bar 17.")
    k, t = track(s, m[1])
    if m[3]:
        b = (int(m[3]) - 1) * 4
        hits = [c for c in t["clips"] if c["at"] is not None and c["at"] <= b < c["at"] + c["for"]]
    else:
        hits = [c for c in t["clips"] if m[2].lower() in (c["name"].lower(), c["id"])]
        hits = [c for c in hits if c["row"]] if len(hits) > 1 and any(c["row"] for c in hits) else hits
    if len(hits) == 1:
        return k, t, hits[0]
    have = ", ".join(f"{c['name']} ({c['row'] or 'bar ' + str(int(c['at'] // 4) + 1)})" for c in t["clips"])
    raise No(f"{k} has {'no' if not hits else 'more than one'} clip '{m[2] or 'at bar ' + m[3]}'. It has: {have or 'none'}." + (" Say which with @bar." if hits else ""))


def setting(s, path):
    """The holder of a setting, its name, and how it's described."""
    if "." not in path:
        raise No(f"'{path}' isn't a setting. Write bass/filter.cutoff, bass.level, or energy.value for a macro." if path.lower() not in (m.lower() for m in s["macros"]) else f"Write {path}.value for a macro's knob.")
    a, b = path.rsplit(".", 1)
    if "/" not in a and any(a.lower() in (k.lower(), t["id"]) for k, t in s["tracks"].items()):
        k, t = track(s, a)
        kind = {"level": "level", "pan": "level", "mute": "mute", "muted": "mute"}.get(b)
        if not kind:
            raise No(f"A track has level, pan and mute. '{b}' is on one of its nodes: {', '.join(k + '/' + n['name'] for n in every_node(t))}.")
        b = "muted" if kind == "mute" else b
        return t.setdefault("strip", {"name": k, "id": t["id"], "is": kind, "set": {"level": 0.0, "pan": 0.0, "muted": "off"}, "moved": {}, "inside": []}), b, NODES[kind][2][b], k + "." + b
    _, n = find_node(s, a)
    d = NODES[n["is"]][2]
    if b not in d:
        raise No(f"{n['name']} is a {n['is']} and has no '{b}'. It has: {', '.join(d)}.")
    return n, b, d[b], path


# ---- edit ------------------------------------------------------------------------------------------------------
DOC = ["id", "bpm", "key", "tracks", "macros", "samples", "players", "rows", "sections", "signatures", "tempos"]
STEPS = {"add": "is name to after set inside sound loop notes row at for file render bars code bpm then", "set": "", "notes": "are add remove bars", "curve": "are in", "connect": "to by", "disconnect": "from", "copy": "to at row name for", "move": "to at row for", "remove": "", "shape": "with amount bars", "keep": "at row"}


def snapshot(s):
    return pickle.loads(pickle.dumps({k: s.get(k, []) for k in DOC}))


def put(s, values, said, touch):
    if not isinstance(values, dict):
        raise No('"set" takes settings and values: {"set": {"bass/filter.cutoff": "400 Hz"}}.')
    for path, v in values.items():
        if path in ("song.tempo", "song.key"):
            if path == "song.key":
                s["key"] = str(v)
            else:
                s["bpm"] = value(str(v).replace("bpm", "").strip(), "Count", 20, 400, None, path)
            touch(path)
            said.append(f"{path} is now {v}")
            continue
        n, k, d, path = setting(s, path)
        if d[0] == "List":
            n["set"][k] = items(d[1], v, path, s)
            said.append(f"{path} now has {len(v)} entries")
        else:
            old = n["set"][k]
            n["set"][k] = value(v, *d[:3], None, path) if not isinstance(d[1], list) else value(v, "Choice", 0, 0, d[1], path)
            said.append(f"{path} {show(old, d[0])} → {show(n['set'][k], d[0])}" + (f" (also moved by {', '.join(a + ' ' + b for a, b in n['moved'][k])})" if n["moved"].get(k) else ""))
        touch(n["id"] + "." + k)


def items(parts, v, path, s):
    if not isinstance(v, list):
        raise No(f"{path} is a list, such as [{{{', '.join(json.dumps(k) + ': ...' for k in parts)}}}].")
    out = []
    for e in v:
        bad = [k for k in e if k not in parts]
        if bad:
            raise No(f"An entry of {path} has no '{bad[0]}'. It has: {', '.join(parts)}.")
        e = {k: value(e[k], p[0], p[1], p[2], None, k) if k in e and not isinstance(p[1], list) else value(e[k], "Choice", 0, 0, p[1], k) if k in e else p[3] for k, p in parts.items()}
        if "sample" in e and e["sample"].lower() not in [x.lower() for x in s["samples"]]:
            raise No(f"There's no sample '{e['sample']}'. Add it first: {{\"add\": \"sample\", \"name\": \"{e['sample']}\", \"file\": \"/path.wav\"}}. Samples: {', '.join(s['samples']) or 'none'}.")
        out.append(e)
    return out


def add_node(s, t, step, said, touch, into=None, after=None):
    kind = str(step.get("is", "")).lower()
    if kind not in NODES or kind in ("level", "mute"):
        raise No(f"There's no node '{kind}'. Nodes: {', '.join(k for k in NODES if k not in ('level', 'mute'))}. `find` says what each does.")
    n = build(s, t, kind, {}, [], step.get("name"), into, after)
    k = next(k for k, x in s["tracks"].items() if x is t)
    put(s, {f"{k}/{n['name']}.{a}": b for a, b in step.get("set", {}).items()}, [], touch)
    for i in step.get("inside", []):
        if kind != "notes":
            raise No("Only a Notes box can have nodes inside.")
        add_node(s, t, i, [], touch, into=n)
    said.append(f"added {k}/{n['name']} ({n['id']})" + (f" with {', '.join(x['name'] for x in n['inside'])} inside" if n["inside"] else ""))
    touch(n["id"])
    return n


def where_clip(s, t, c, step, name):
    """Puts a clip in a row or on the timeline, and checks nothing's there."""
    if ("row" in step) == ("at" in step):
        raise No('Say where the clip goes: "row": "Row 1" for the grid, or "at": "17|1" for the timeline. Not both.')
    if "row" in step:
        r = next((r for r in s["rows"] if r.lower() == str(step["row"]).lower()), None)
        if not r:
            raise No(f"There's no row '{step['row']}'. Rows: {', '.join(s['rows'])}. Add one with {{\"add\": \"row\", \"name\": \"{step['row']}\"}}.")
        x = next((x for x in t["clips"] if x["row"] == r and x is not c), None)
        if x:
            raise No(f"{name} already has {x['name']} in {r}. Use another row, or remove that one first.")
        c.update(row=r, at=None)
        c["for"] = None
        return r
    c.update(row=None, at=place(step["at"]))
    c["for"] = length(step["for"]) if "for" in step else (c["for"] or c["loop"])
    for x in t["clips"]:
        if x is not c and x["at"] is not None and x["at"] < c["at"] + c["for"] and c["at"] < x["at"] + x["for"]:
            raise No(f"{name} already has {x['name']} at bars {int(x['at'] // 4) + 1}-{int((x['at'] + x['for'] - 1) // 4) + 1}. Move or remove it first.")
    return f"bars {int(c['at'] // 4) + 1}-{int((c['at'] + c['for'] - 1) // 4) + 1}"


def step_add(s, st, said, touch):
    what = str(st["add"]).lower()
    if what == "track":
        name = need(st, "name", '{"add": "track", "name": "Bass"}')
        if any(name.lower() == k.lower() for k in s["tracks"]) or re.search(r"[/.@]", name):
            raise No(f"There's already a track '{name}', or it has / . or @ in it. Use another name.")
        sound = str(st.get("sound", "")).lower()
        if sound and sound not in SOUNDS:
            raise No(f"There's no sound '{sound}'. Sounds: {', '.join(SOUNDS)}.")
        t = s["tracks"][name] = {"id": fresh(s, "t"), "nodes": [], "clips": [], "to": "main"}
        for n in SOUNDS[sound][1] if sound else []:
            build(s, t, n[0], n[1], n[2] if len(n) > 2 else [])
        said.append(f"added track {name} ({t['id']})" + (f": {', '.join(n['name'] for n in every_node(t))}" + (f". Rows: {', '.join(rows_of(t))}" if rows_of(t) else "") if sound else ", empty"))
        touch(t["id"])
    elif what == "clip":
        k, t = track(s, need(st, "to", '{"add": "clip", "to": "bass", ...}'))
        c = {"id": fresh(s, "c"), "name": st.get("name", "Clip"), "loop": length(st.get("loop", "1 bar")), "row": None, "at": None, "for": None, "notes": {}}
        c["notes"] = fits(notes(st.get("notes", ""), rows_of(t)), c)
        w = where_clip(s, t, c, st, k)
        t["clips"].append(c)
        said.append(f"added {k}/{c['name']} ({c['id']}), {number(float(c['loop'] / 4))} bars, {len(c['notes'])} notes, in {w}")
        touch(c["id"])
        return c
    elif what == "node":
        k, t = track(s, need(st, "to", '{"add": "node", "is": "phaser", "to": "bass"}').split("/")[0])
        into = find_node(s, st["to"])[1] if "/" in st["to"] else None
        after = find_node(s, st["after"] if "/" in st["after"] else k + "/" + st["after"])[1] if "after" in st else None
        if after is not None and into is None:
            into = next((n for n in t["nodes"] if after in n["inside"]), None)
        n = add_node(s, t, st, said, touch, into, after)
        said[-1] += f". Order now: {' → '.join(x['name'] for x in (into['inside'] if into else t['nodes']))}"
        return n
    elif what == "sample":
        name = need(st, "name", '{"add": "sample", "name": "thud", "file": "/path/thud.wav"}')
        if "render" in st:
            track(s, st["render"])
            bars(need(st, "bars", '"bars": "17-20"'))
            s["samples"][name] = f"rendered from {st['render']} bars {st['bars']}"
        else:
            f = Path(need(st, "file", '"file": "/path/thud.wav"'))
            if not f.is_file():
                raise No(f"There's no file at {f}.")
            s["samples"][name] = f"{f.name}, {f.stat().st_size // 1000 + 1} KB"
        said.append(f"added sample {name}: {s['samples'][name]}")
        touch("sample " + name)
    elif what == "macro":
        s["macros"][need(st, "name", '{"add": "macro", "name": "Energy"}')] = {"id": fresh(s, "n"), "is": "macro", "name": st["name"], "set": {"value": 0.0}, "moved": {}, "inside": []}
        said.append(f"added macro {st['name']}")
    elif what == "row":
        s["rows"].append(st.get("name", f"Row {len(s['rows']) + 1}"))
        said.append(f"added row {s['rows'][-1]}")
    elif what == "section":
        s["sections"].append([need(st, "name", HELP["section"]), int(place(need(st, "at", HELP["section"])))])
        s["sections"].sort(key=lambda x: x[1])
        said.append(f"added section {st['name']} at {st['at']}")
    elif what in ("tempo", "signature"):
        place(need(st, "at", HELP[what]))
        said.append(f"added {what} {need(st, 'bpm' if what == 'tempo' else 'is', HELP[what])} at {st['at']}")
    elif what == "player":
        name, code, to = need(st, "name", HELP["player"]), need(st, "code", HELP["player"]), need(st, "to", HELP["player"])
        src = {} if to == "song" or "." in to else find_clip(s, to)[2]["notes"]
        s["players"][name] = {"to": to, "code": code, "by": s["who"]}
        said.append(f"added player {name} on {to}, stopped. {rehearse(code, src)} Start it with cue {{\"start\": \"{name}\"}}")
        touch("player " + name)
    else:
        raise No(f"'{what}' can't be added. You can add: track, clip, node, sample, macro, row, section, tempo, signature, player.")


def rehearse(code, src):
    """Runs a player's code twice, as dawai would before letting it in."""
    import shutil, subprocess
    if "loop" not in code:
        raise No("A player's code needs a function called loop. " + HELP["player"].split("\n")[1])
    if not shutil.which("node"):
        return "(This pretend dawai can't run it here.)"
    ns = json.dumps([{"at": float(b), "pitch": p, "length": float(l), "velocity": v} for (b, p), (l, v) in src.items()])
    js = f"{code}\nfor(let n=1;n<3;n++){{let k=n*7;const o=loop({{n,random:()=>(k=(k*16807)%2147483647)/2147483647,notes:{ns},key:'F minor',bars:4,tracks:{{}}}});console.log(Array.isArray(o)?o.length+' notes':JSON.stringify(o).slice(0,80))}}"
    r = subprocess.run(["node", "-e", js], capture_output=True, text=True, timeout=5)
    if r.returncode:
        raise No("That player's code failed when dawai tried it: " + next((l for l in r.stderr.splitlines() if "Error" in l), "it stopped"))
    return "Tried for 2 loops: " + ", then ".join(r.stdout.split("\n")[:2]) + "."


def fits(ns, c):
    for b, p in ns:
        if b >= c["loop"]:
            raise No(f"There's a note at {at(b)}, but the clip is {number(float(c['loop'] / 4))} bars long. Make the clip longer with \"loop\", or move the note.")
    return ns


def need(st, k, how):
    if k not in st:
        raise No(f"This step needs \"{k}\". Such as: {how}")
    return st[k]


def one_step(s, st, said, touch):
    verbs = [k for k in st if k in STEPS and not (k == "add" and "notes" in st and st["add"] != "clip") and not (k == "notes" and st.get("add") == "clip")]
    if len(verbs) != 1:
        raise No(f"A step starts with one of: {', '.join(STEPS)}. This one has {', '.join(verbs) or 'none of them'}: {json.dumps(st)[:120]}")
    verb = verbs[0]
    odd = [k for k in st if k != verb and k not in STEPS[verb].split()]
    if odd:
        raise No(f"\"{verb}\" doesn't take \"{odd[0]}\". It takes: {', '.join(STEPS[verb].split()) or 'nothing more'}.")
    if verb == "add":
        step_add(s, st, said, touch)
    elif verb == "set":
        put(s, st["set"], said, touch)
    elif verb == "notes":
        k, t, c = find_clip(s, st["notes"])
        r, old = rows_of(t), len(c["notes"])
        a, b = bars(st["bars"]) if "bars" in st else (0, c["loop"])
        if not any(x in st for x in ("are", "add", "remove")):
            raise No('"notes" needs "are" (replaces them), "add" or "remove".')
        if "are" in st:
            new = notes(st["are"], r)
            if "bars" in st and new and all(x[0] < b - a for x in new) and a > 0:
                raise No(f"Bars count from the clip's start, so notes for bars {st['bars']} start at {at(a)}, not 1|1.")
            c["notes"] = {x: y for x, y in c["notes"].items() if not a <= x[0] < b} | new
        for line in str(st.get("remove", "")).splitlines():
            key = (lambda q: (place(q[0]), r.get(q[1].lower(), pitch(q[1])) if len(q) > 1 else None))(line.split())
            if key not in c["notes"]:
                raise No(f"There's no note '{line}' in {k}/{c['name']}. It has:\n{write(c['notes'], r)}")
            del c["notes"][key]
        c["notes"] |= notes(st.get("add", ""), r)
        fits(c["notes"], c)
        said.append(f"{k}/{c['name']}: {old} notes → {len(c['notes'])}")
        touch(c["id"])
    elif verb == "curve":
        n, k, d, path = setting(s, st["curve"])
        pts = []
        for line in need(st, "are", '"are": "17|1 400 Hz line\\n21|1 2 kHz hold"').splitlines():
            m = re.fullmatch(r"\s*(\S+)\s+(.+?)(?:\s+(line|hold|smooth))?\s*", line)
            if not m:
                raise No(f"'{line}' isn't a point. Write place, value and line, hold or smooth: 17|1 400 Hz line.")
            pts.append((place(m[1]), value(m[2], d[0], *(d[1:3] if not isinstance(d[1], list) else (0, 0)), d[1] if isinstance(d[1], list) else None, path)))
        if "in" in st:
            find_clip(s, st["in"])
        said.append(f"{path} has a curve of {len(pts)} points" + (f" in {st['in']}" if "in" in st else f", bars {int(pts[0][0] // 4) + 1} to {int(pts[-1][0] // 4) + 1}"))
        touch(n["id"] + "." + k)
    elif verb == "connect":
        connect(s, st, said, touch)
    elif verb == "disconnect":
        n, k, d, path = setting(s, need(st, "from", '"from": "bass/filter.cutoff"'))
        src = find_node(s, st["disconnect"])[1]["name"]
        if src not in [a for a, _ in n["moved"].get(k, [])]:
            raise No(f"{st['disconnect']} doesn't move {path}. It's moved by: {', '.join(a for a, _ in n['moved'].get(k, [])) or 'nothing'}.")
        n["moved"][k] = [x for x in n["moved"][k] if x[0] != src]
        said.append(f"{src} no longer moves {path}")
        touch(n["id"] + "." + k)
    elif verb in ("copy", "move"):
        k, t, c = find_clip(s, st[verb])
        if verb == "copy":
            c = {**c, "id": fresh(s, "c"), "notes": dict(c["notes"]), "name": st.get("name", c["name"]), "for": None}
        k2, t2 = track(s, st.get("to", k))
        w = where_clip(s, t2, c, st, k2)
        if verb == "move":
            t["clips"].remove(c)
        t2["clips"].append(c)
        said.append(f"{'copied' if verb == 'copy' else 'moved'} {k}/{c['name']} to {k2}, {w}" + (f" ({c['id']})" if verb == "copy" else ""))
        touch(c["id"])
    elif verb == "remove":
        p = st["remove"]
        if "@" in p or "/" in p:
            try:
                k, t, c = find_clip(s, p)
                t["clips"].remove(c)
                touch(c["id"])
            except No as no_clip:
                if "@" in p:
                    raise
                try:
                    t, n = find_node(s, p)
                except No as no_node:
                    raise No(f"{no_node} {no_clip}")
                (next((b["inside"] for b in t["nodes"] if n in b["inside"]), t["nodes"])).remove(n)
                touch(n["id"])
        elif p in s["players"]:
            del s["players"][p]
        else:
            k, t = track(s, p)
            del s["tracks"][k]
            touch(t["id"])
        said.append(f"removed {p}")
    elif verb == "shape":
        k, t, c = find_clip(s, st["shape"])
        w = str(st.get("with", "")).lower()
        if w not in TOOLS:
            raise No(f"There's no note tool '{w}'. Note tools: {'; '.join(a + (' (' + b + ')' if b else '') for a, b in TOOLS.items())}.")
        move = {"octave up": 12, "octave down": -12, "transpose": st.get("amount", 0)}.get(w, 0)
        c["notes"] = {(b + (Fraction(1, 4) * Fraction(int(st.get("amount", 50)) - 50, 50) if w == "swing" and b * 4 % 2 == 1 else 0), p + int(str(move).split()[0])): v for (b, p), v in c["notes"].items()}
        said.append(f"{k}/{c['name']}: {w}" + (f" {st['amount']}" if "amount" in st else "") + f", {len(c['notes'])} notes")
        touch(c["id"])
    else:
        keep(s, st, said, touch)


def connect(s, st, said, touch):
    src, to = st["connect"], need(st, "to", '"to": "bass/filter.cutoff"')
    if to.endswith(".trigger") or "." not in to:
        if to.endswith(".trigger"):
            n = find_node(s, to[:-8])[1]
            if "trigger" not in NODES[n["is"]][1]:
                raise No(f"{n['name']} has no trigger. Nodes with one: compressor.")
        else:
            track(s, to)
            amount(need(st, "by", '"by": "-12 dB"'), "Level", to)
        rows = {r: k for k, t in s["tracks"].items() for r in rows_of(t)}
        if src.lower() not in rows:
            track(s, src.split("/")[0])
        said.append(f"{src} ({'a row of ' + rows[src.lower()] if src.lower() in rows else 'track'}) now {'triggers ' + to[:-8] if to.endswith('.trigger') else 'also goes to ' + to + ' at ' + st['by']}")
        touch(to)
        return
    n, k, d, path = setting(s, to)
    a = find_node(s, src if "/" in src or src.lower() in [m.lower() for m in s["macros"]] else src)[1]
    if a["is"] not in ("macro", "lfo", "envelope"):
        raise No(f"{a['name']} makes sound, so it can't move a setting. Macros, LFOs and envelopes can.")
    if isinstance(d[1], list) or d[0] == "List":
        raise No(f"{path} is a choice, so it can't be moved. Use a curve with hold points.")
    by = amount(need(st, "by", '"by": "+12 st"'), d[0], path)
    n["moved"][k] = [x for x in n["moved"].get(k, []) if x[0] != a["name"]] + [[a["name"], by]]
    said.append(f"{a['name']} moves {path} by {by} at full")
    touch(n["id"] + "." + k)


def keep(s, st, said, touch):
    now = int(s["clock"] // 4)
    m = re.fullmatch(r"last (\d+) bars?", str(st["keep"]))
    n = int(m[1]) if m else (lambda x: int((x[1] - x[0]) // 4))(bars(str(st["keep"]).replace("bars ", "")))
    if n > now:
        raise No(f"Only {now} bars have been heard so far. Keep up to that many.")
    start, done = place(need(st, "at", HELP["keep"])), []
    for k, c in s["live"].items():
        t = s["tracks"].get(k)
        x = t and next((x for x in t["clips"] if x["name"] == c and x["row"]), None)
        if x:
            y = {**x, "id": fresh(s, "c"), "notes": dict(x["notes"]), "for": None}
            where_clip(s, t, y, {"at": st["at"], "for": f"{n} bars"}, k)
            t["clips"].append(y)
            done.append(f"{k}@{int(start // 4) + 1}")
            touch(y["id"])
    said.append(f"kept {n} bars at bars {int(start // 4) + 1}-{int(start // 4) + n}: {', '.join(done)}" + (f"; and {', '.join(s['ramps'])} as {'a curve' if len(s['ramps']) == 1 else 'curves'}" if s["ramps"] else ""))
