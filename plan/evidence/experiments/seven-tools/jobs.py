#!/usr/bin/env python3
"""Throwaway. Plays the five jobs through the pretend dawai and writes what was said to jobs.md."""
import json, math, os, struct, subprocess, tempfile, wave
from pathlib import Path
HERE = Path(__file__).parent
TMP = Path(tempfile.mkdtemp())
for name, hz, ms in (("thud", 55, 250), ("crack", 190, 120), ("tick", 7000, 40), ("tshh", 6000, 400)):
    with wave.open(str(TMP / f"{name}.wav"), "wb") as w:
        w.setnchannels(1), w.setsampwidth(2), w.setframerate(48000)
        n = 48 * ms
        w.writeframes(b"".join(struct.pack("<h", int(30000 * math.sin(i * hz * math.tau / 48000) * (1 - i / n) ** 2)) for i in range(n)))
VARY = "function loop({n, random, tracks}) { const busy = n % 4 == 0; return { Drums: tracks.Drums.filter(x => x.pitch != 42 || random() > 0.25), Bass: tracks.Bass.map(x => ({...x, pitch: x.pitch + (busy && random() > 0.5 ? 12 : 0), velocity: x.velocity - Math.floor(random() * 15)})), Chords: tracks.Chords.map(x => ({...x, at: x.at + (n % 2) * 0.5, length: x.length - 0.5})) } }"
add = lambda n, f: {"add": "sample", "name": n, "file": str(TMP / f"{f}.wav")}
rec = lambda s, n: {"sample": s, "lowest": n, "highest": n, "follow": "off"}
JOBS = [
    ("A script that rewrites every part on each loop, and undoes as one thing", "", [
        ("find", {"for": ["how do players work"]}),
        ("edit", {"say": "every part changes each time round", "steps": [{"add": "player", "name": "restless", "to": "song", "code": VARY}]}),
        ("cue", {"do": [{"start": "restless"}]}),
        ("look", {"wait": 8, "at": ["players"]}), ("look", {"wait": 8, "at": ["players"]}),
        ("undo", {}), ("look", {"at": ["players", "log"]})]),
    ("A drum kit from samples the agent made", "", [
        ("find", {"for": ["how do I make a drum kit"]}),
        ("edit", {"say": "a kit from my own sounds", "steps": [add("my kick", "thud"), add("my snare", "crack"), add("my hat", "tick"), add("my open hat", "tshh"), {"add": "track", "name": "Kit"},
            {"add": "node", "is": "notes", "name": "voices", "to": "kit", "set": {"until": "the end", "rows": [{"name": "kick", "note": "C2"}, {"name": "snare", "note": "D2"}, {"name": "hat", "note": "F#2", "choke": 1}, {"name": "open hat", "note": "Bb2", "choke": 1}]},
             "inside": [{"is": "sampler", "set": {"samples": [rec("my kick", "C2"), rec("my snare", "D2"), rec("my hat", "F#2"), rec("my open hat", "Bb2")]}}]},
            {"add": "clip", "to": "kit", "name": "Beat", "loop": "2 bars", "row": "Row 1", "notes": "kick     |x.....x.x.......|x.....x...x.....|\nsnare    |....X.......X...|....X.......X..o|\nhat      |x.x.x.x.x.x.x...|x.x.x.x.x.x.x...|\nopen hat |..............x.|..............x.|"}]}),
        ("hear", {"what": ["kit"], "note": "C2 1"}), ("hear", {"what": ["kit"], "note": "E2 1"}),
        ("cue", {"do": [{"launch": "kit/Beat"}, {"stop": "drums"}], "when": "4 bars"})]),
    ("A 16-bar ramp, and a person grabs the knob halfway", "grab", [
        ("cue", {"do": [{"ramp": "energy", "to": "90 %", "over": "16 bars"}]}),
        ("look", {"wait": 12, "at": ["energy"]}), ("look", {"wait": 25, "at": ["energy"]})]),
    ("A new instrument from nodes, then one note of it", "", [
        ("edit", {"try": "swirl", "steps": [{"add": "track", "name": "Lead"},
            {"add": "node", "is": "notes", "name": "voice", "to": "lead", "set": {"release": "250 ms"}, "inside": [{"is": "saw", "name": "low", "set": {"tune": "-0.08 st"}}, {"is": "saw", "name": "high", "set": {"tune": "0.08 st"}}, {"is": "filter", "set": {"cutoff": "500 Hz"}}, {"is": "envelope", "set": {"decay": "600 ms", "sustain": "20 %"}}]},
            {"add": "node", "is": "phaser", "to": "lead"}, {"add": "node", "is": "lfo", "name": "slow", "to": "lead", "set": {"cycle": "16 beats"}},
            {"connect": "lead/envelope", "to": "lead/filter.cutoff", "by": "+36 st"}, {"connect": "lead/slow", "to": "lead/phaser.centre", "by": "+12 st"}]}),
        ("hear", {"try": "swirl", "what": ["lead"], "note": "F3 2 v100"}),
        ("edit", {"apply": "swirl", "say": "a swirling two-saw lead"}), ("look", {"at": ["lead"]})]),
    ("Turning a jam into a song: \"keep what I'm hearing as bars 33-40\"", "", [
        ("edit", {"say": "a new bass idea", "steps": [{"add": "clip", "to": "bass", "name": "Idea", "row": "Row 2", "loop": "2 bars", "notes": "1|1 F1 .75 v110\n1|2.5 F1 .5\n1|4 Ab1 .5\n2|1 F1 .75 v110\n2|3 C2 .5\n2|4.5 Eb2 .5"}]}),
        ("cue", {"do": [{"launch": "bass/Idea"}, {"stop": "chords"}]}), ("look", {"wait": 17, "at": ["log"]}),
        ("edit", {"say": "keep the jam", "steps": [{"keep": "last 8 bars", "at": "33|1"}]}),
        ("edit", {"say": "lift: chords back, bass up", "steps": [{"add": "section", "name": "Lift", "at": "41|1"}, {"copy": "drums@33", "at": "41|1"}, {"copy": "bass@33", "at": "41|1"}, {"copy": "chords/Loop", "at": "41|1", "for": "8 bars"}, {"shape": "bass@41", "with": "octave up"}]}),
        ("hear", {"what": ["bass", "chords"], "bars": "41-48"}), ("cue", {"do": [{"back": True}, {"play": "33|1"}]}), ("project", {"do": "export", "bars": "33-48"})]),
]
out = ["# The five jobs, on the pretend dawai", "", "Written by `jobs.py`. The notes, names, values and refusals are worked out. Loudness, peaks and tails are made up.", ""]
for i, (title, story, calls) in enumerate(JOBS):
    env = {**os.environ, "DAWAI": str(TMP / str(i)), "STORY": story, "PYTHONDONTWRITEBYTECODE": "1"}
    say = lambda tool, a: subprocess.run([str(HERE / "serve.py"), tool, json.dumps(a, ensure_ascii=False)], env=env, capture_output=True, text=True)
    say("look", {})
    out += [f"## {i + 1}. {title}", "", "```"]
    for tool, a in calls:
        r = say(tool, {"me": "Juniper", **a})
        assert not r.stderr, r.stderr
        out += [f"→ {tool} {json.dumps(a, ensure_ascii=False)}".replace(str(TMP), "~/sounds"), r.stdout.rstrip(), ""]
    out[-1] = "```"
    out.append("")
(HERE / "jobs.md").write_text("\n".join(out))
