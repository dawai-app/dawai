// Two made-up songs: a busy one and a nearly empty one. Nothing here is anybody's.
const COLOURS = ["#fd7f44", "#ffb340", "#f2dd5a", "#5ad173", "#50cbdc", "#9099ff", "#eb8ede", "#f88fae", "#b0de49", "#4fd9b4", "#5ab7f9", "#c699f8"];
const K = {
  EQ: [["Low", 0.45, "−1 dB"], ["Mid", 0.5, "0 dB"], ["High", 0.6, "+2 dB"]],
  Filter: [["Cutoff", 0.62, "1.6 kHz"], ["Resonance", 0.3, "30 %"], ["Drive", 0.15, "15 %"]],
  Drive: [["Amount", 0.4, "40 %"], ["Tone", 0.55, "55 %"], ["Mix", 1, "100 %"]],
  Compressor: [["Threshold", 0.55, "−18 dB"], ["Ratio", 0.35, "4 : 1"], ["Release", 0.4, "120 ms"], ["Make-up", 0.3, "+3 dB"]],
  Echo: [["Time", 0.4, "3/16"], ["Feedback", 0.45, "45 %"], ["Mix", 0.3, "30 %"]],
  Reverb: [["Size", 0.7, "70 %"], ["Decay", 0.6, "3.2 s"], ["Mix", 1, "100 %"]],
  Chorus: [["Rate", 0.3, "0.4 Hz"], ["Depth", 0.5, "50 %"], ["Mix", 0.4, "40 %"]],
  Phaser: [["Rate", 0.2, "0.2 Hz"], ["Depth", 0.6, "60 %"], ["Mix", 0.5, "50 %"]],
  Clipper: [["Push", 0.35, "+4 dB"], ["Ceiling", 0.9, "−0.5 dB"]],
  Crusher: [["Bits", 0.4, "8 bits"], ["Rate", 0.5, "11 kHz"], ["Mix", 0.6, "60 %"]],
  Limiter: [["Ceiling", 0.92, "−1 dB"], ["Release", 0.3, "80 ms"]],
  Width: [["Width", 0.6, "120 %"], ["Low mono", 0.3, "120 Hz"]],
  Tape: [["Drive", 0.3, "30 %"], ["Wow", 0.15, "15 %"], ["Tone", 0.5, "50 %"]],
  Gate: [["Threshold", 0.4, "−30 dB"], ["Hold", 0.3, "40 ms"]],
  Sampler: [["Start", 0, "0 ms"], ["Pitch", 0.5, "0 st"], ["Decay", 0.6, "600 ms"]],
  "Kick drum": [["Pitch", 0.3, "48 Hz"], ["Punch", 0.6, "60 %"], ["Decay", 0.45, "320 ms"]],
  "Metal noise": [["Tone", 0.7, "8 kHz"], ["Decay", 0.2, "60 ms"]],
  Saw: [["Detune", 0.2, "7 ct"], ["Shape", 0.5, "50 %"], ["Attack", 0.05, "2 ms"]],
  "Two oscillators": [["Mix", 0.5, "50 %"], ["Detune", 0.3, "11 ct"], ["Attack", 0.2, "40 ms"]],
  "FM pair": [["Ratio", 0.5, "2 : 1"], ["Amount", 0.45, "45 %"], ["Decay", 0.5, "500 ms"]],
  Grains: [["Size", 0.4, "90 ms"], ["Spray", 0.6, "60 %"], ["Pitch", 0.5, "0 st"]],
};
let made = 0;
const box = (name, more = {}) => ({ id: "x" + ++made, name, knobs: (K[name] ?? [["Amount", 0.5, "50 %"], ["Mix", 0.5, "50 %"]]).map(([n, v, t]) => ({ n, v, t })), ...more });
const chain = (list) => list.map((n) => box(n));
const SENDS = [["hall", "A"], ["dub", "B"], ["room", "C"], ["crush", "D"]];

function busy() {
  // name, boxes, clips by row (- is none), level, pan, sends A–D, where it comes out
  const t = (name, boxes, clips, level, pan, sends, out = "main", more = {}) => ({ id: "t" + ++made, name, boxes: chain(boxes), clips, level, pan, sends: { hall: sends[0], dub: sends[1], room: sends[2], crush: sends[3] }, out, playing: 1, ...more });
  const tracks = [
    t("Kick", ["Kick drum", "Clipper"], ["Four floor", "Four floor", "Broken", "Half time", "-", "-"], 0.78, 0.5, [0, 0, 0.2, 0], "drums"),
    t("Kick top", ["Sampler", "EQ"], ["Click", "Click", "-", "-", "-", "-"], 0.55, 0.5, [0, 0, 0.3, 0], "drums"),
    t("Snare", ["Sampler", "EQ", "Compressor"], ["-", "Backbeat", "Backbeat", "Rolls", "Ghosts", "-"], 0.7, 0.5, [0.35, 0, 0.55, 0], "drums"),
    t("Clap", ["Sampler", "Reverb"], ["-", "Two and four", "Late", "-", "-", "-"], 0.6, 0.45, [0.5, 0.2, 0.4, 0], "drums"),
    t("Closed hats", ["Metal noise", "Filter"], ["Sparse", "Sixteens", "Offbeat", "Shuffle", "-", "-"], 0.52, 0.6, [0, 0, 0.3, 0], "drums", { waits: true }),
    t("Open hats", ["Metal noise", "EQ"], ["-", "Offbeat", "-", "Long", "-", "-"], 0.48, 0.38, [0.15, 0, 0.25, 0], "drums"),
    t("Ride", ["Sampler"], ["-", "-", "Bell", "Wash", "-", "-"], 0.4, 0.68, [0.3, 0, 0, 0], "drums", { playing: -1 }),
    t("Percussion loop, dusty", ["Sampler", "Filter", "Tape"], ["Dust", "Backbeat", "Toms", "-", "-", "-"], 0.5, 0.3, [0.2, 0.4, 0.2, 0.3], "drums"),
    t("Shaker", ["Sampler", "Gate"], ["-", "Eighths", "-", "-", "-", "-"], 0.42, 0.7, [0, 0, 0.35, 0], "drums"),
    t("Sub", ["Saw", "Filter"], ["Root", "Root", "Walk", "-", "-", "-"], 0.72, 0.5, [0, 0, 0, 0]),
    t("Bass", ["Saw", "Filter", "Drive", "Phaser", "Compressor"], ["Long notes", "Answer", "Rolling", "Climb", "Held", "-"], 0.68, 0.5, [0, 0.25, 0, 0.45], "main", { by: "moss", levelOff: true }),
    t("Bass answers", ["FM pair", "Drive"], ["-", "Growl", "-", "Two bars", "-", "-"], 0.5, 0.42, [0, 0.35, 0, 0.6]),
    t("Chords", ["Two oscillators", "Filter", "Chorus", "Compressor"], ["One pad", "Stabs", "Four chords", "Held", "-", "-"], 0.58, 0.5, [0.55, 0.2, 0, 0], "main", { waits: true }),
    t("Pad, wide and slow", ["Two oscillators", "Chorus", "Reverb"], ["Slow swell", "Slow swell", "-", "-", "-", "-"], 0.44, 0.5, [0.7, 0, 0, 0]),
    t("Stabs", ["Saw", "Filter", "Echo"], ["-", "Short", "Late", "-", "-", "-"], 0.5, 0.35, [0.3, 0.6, 0, 0], "main", { playing: -1 }),
    t("Arp", ["FM pair", "Echo"], ["Up", "Up and down", "Thirds", "-", "-", "-"], 0.46, 0.64, [0.4, 0.5, 0, 0]),
    t("Lead", ["FM pair", "Echo", "EQ"], ["-", "Bell line", "Reply", "High", "-", "-"], 0.6, 0.5, [0.45, 0.35, 0, 0.1], "main", { levelOff: true }),
    t("Voice", ["Sampler", "EQ", "Compressor", "Echo"], ["Breath", "Chop", "Whole phrase", "-", "-", "-"], 0.64, 0.5, [0.5, 0.3, 0.1, 0]),
    t("Rain on a tin roof", ["Grains", "Filter"], ["Rain on tin", "Frozen", "Tape breath", "-", "-", "-"], 0.35, 0.5, [0.6, 0, 0, 0]),
    { ...t("Drum bus", ["EQ", "Compressor", "Clipper"], [], 0.75, 0.5, [0.1, 0, 0, 0.2]), id: "drums", gets: "9 tracks come out here" },
    { ...t("Big hall", ["Reverb", "EQ"], [], 0.6, 0.5, [null, 0, null, null]), id: "hall", letter: "A" },
    { ...t("Dub echo", ["Echo", "Filter", "Tape"], [], 0.55, 0.5, [0.3, null, 0, 0]), id: "dub", letter: "B" },
    { ...t("Small room", ["Reverb"], [], 0.5, 0.5, [null, null, null, 0]), id: "room", letter: "C" },
    { ...t("Crushed", ["Crusher", "Drive", "Compressor"], [], 0.4, 0.5, [0.15, null, null, null]), id: "crush", letter: "D" },
  ];
  tracks.forEach((t, i) => { t.colour = COLOURS[i % 12]; });
  const m = (n, v, moves, more = {}) => ({ n, v, moves, t: Math.round(v * 100) + " %", ...more });
  return {
    name: "Night ferry", bpm: "122 bpm", sig: "4/4", key: "F minor", at: "21.2", rows: ["Intro", "Drop", "Drop 2", "Break", "Odd bits", ""],
    tracks, sends: SENDS,
    master: { id: "main", name: "Master", clips: [], boxes: chain(["EQ", "Compressor", "Tape", "Width", "Clipper", "Limiter"]), level: 0.82, levelOff: true },
    macros: [m("Energy", 0.7, "6 things", { off: true }), m("Dirt", 0.52, "Bass Filter, Bass Drive", { by: "Pico" }), m("Space", 0.3, "4 things", { off: true }), m("Brightness", 0.61, "3 things"), m("Low end", 0.5, "Sub, Bass"), m("Swing", 0.2, "5 things"), m("Tape", 0.55, "3 things"), m("Haze", 0.62, "Pad, wide and slow", { off: true }), m("Crush", 0.69, "Crushed level"), m("Lift", 0.76, "4 things"), m("Drum room", 0.35, "Small room level"), m("Voice throw", 0, "Voice to Dub echo"), m("Width", 0.5, "Master Width"), m("Last chorus", 0.1, "9 things")],
    waiting: [{ who: "moss", track: "Bass", text: "swap to “Rolling”", bar: 23, w: 1.6 }, { who: "pico", track: "Closed hats", text: "open the filter a little", bar: 25, w: 1.7 }, { who: "moss", track: "Chords", text: "thin out the low notes", bar: 28, w: 1.4 }],
    players: [["pico", "Hat variations", "Closed hats"], ["moss", "Drifting grains", "Rain on a tin roof"]],
    log: [["moss", "Bass", "made it answer the kick", "bars 17–32"], ["pico", "Closed hats", "wrote “Offbeat”", "Clips"], ["you", "Bass", "turned the cutoff down", "bar 9"], ["moss", "Rain on a tin roof", "built it from your recording", "bar 6"], ["pico", "Drum bus", "added a Clipper", "bar 4"]],
    sections: [["Intro", 1, 9], ["Build", 9, 17], ["Drop", 17, 33], ["Break", 33, 41], ["Drop 2", 41, 57], ["Outro", 57, 65]],
    agents: [["moss", "Moss", 1], ["pico", "Pico", 0]],
  };
}
function nearlyEmpty() {
  const s = busy();
  const kick = { ...s.tracks[0], name: "Kick", out: "main", clips: ["Four floor", "-", "-", "-", "-", "-"], playing: 0, sends: {} };
  return { ...s, name: "New song", key: "No key", at: "1.1", rows: ["", "", "", "", "", ""], tracks: [kick], sends: [], master: { id: "main", name: "Master", clips: [], boxes: chain(["Limiter"]), level: 0.82 }, macros: [], waiting: [], players: [], log: [["you", "Kick", "added a clip", "just now"]], sections: [], agents: [] };
}

// What the browser holds. `drag`: what a drop does with it.
const LIBRARY = [
  ["Instruments", [["Saw bass", "Round and low", "sound"], ["Two oscillators", "Pads and chords", "sound"], ["FM pair", "Bells and growls", "sound"], ["Grains", "Clouds from a recording", "sound"], ["Kick drum", "Made, not recorded", "sound"], ["Clap", "Made, not recorded", "sound"], ["Cold organ", "Yours", "sound", "yours"]]],
  ["Effects", [["Compressor", "Evens out, or ducks", "effect"], ["Echo", "Repeats in time", "effect"], ["EQ", "Low, mid and high", "effect"], ["Filter", "Takes away highs or lows", "effect"], ["Phaser", "Slow sweeps", "effect"], ["Reverb", "Rooms and halls", "effect"], ["Drive", "Warm to broken", "effect"], ["Width", "Narrow to wide", "effect"]]],
  ["Effect chains", [["Glue for drums", "EQ, Compressor, Clipper", "chain", "yours"], ["Dub throw", "Echo, Filter, Tape", "chain", "yours"], ["Loud but alive", "EQ, Compressor, Limiter", "chain"]]],
  ["In this song", [["Harbour rain.wav", "2:14 · recorded", "sample"], ["Voice, take 3.wav", "0:41", "sample"], ["Night ferry, bars 17–32.wav", "0:31 · bounce", "sample"]]],
];
const FOLDERS = [["Field recordings", [["Ferry engine.wav", "1:02", "sample"], ["Gulls, far away.wav", "0:48", "sample"], ["Rope on metal.wav", "0:03", "sample"], ["Steps in a stairwell.wav", "0:19", "sample"]]], ["Drum hits", [["Kick, felt.wav", "0:01", "sample"], ["Rim, dry.wav", "0:01", "sample"], ["Shaker loop 122.wav", "0:08", "sample"], ["Snare, paper.wav", "0:01", "sample"]]], ["Old tapes", [["Choir, side B.wav", "3:20", "sample"], ["Piano, out of tune.wav", "0:26", "sample"]]]];
const CHAINS = { "Glue for drums": ["EQ", "Compressor", "Clipper"], "Dub throw": ["Echo", "Filter", "Tape"], "Loud but alive": ["EQ", "Compressor", "Limiter"] };
