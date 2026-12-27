// What the three views need to be drawn, in plain words. They own none of it: whoever connects them to the core turns
// the song into this, and turns `Act` into the same actions agents send.
// The types are in `model/`, a file for each part. Everything is taken from here.
export * from "./model/graph.ts";
export * from "./model/racks.ts";
export * from "./model/mixer.ts";
export * from "./model/browser.ts";
export * from "./model/track.ts";
export * from "./model/lanes.ts";
export * from "./model/agents.ts";
export * from "./model/master.ts";
export * from "./model/song.ts";
