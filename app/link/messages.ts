// Everything the window and dawai say to each other. The chief architect decides what's in here. There's an example of each
// in crates/link/messages/, which the tests on both sides read.
//
// There are two connections. On the first nothing is lost, and everything comes in order. The second only has what can be
// dropped, so far the position, and never holds up the first. Each message is one JSON text, and `is` says which it is.
// And there's one more for each sound file that the window brings, while it does, and one for each folder that a person picks
// in the Mac app. A window can also have one for the folders of sounds that were picked: see the end.
//
// - Both start with the window's `hello`. On the first dawai answers with `hello`, `nodes` and `whole`, in that order.
// - After `whole`, each `change` comes in order. `whole` can come again at any time, and then it's what's true.
// - The answer to what made a change comes inside that change, so what's new is never there twice. Whatever else a request
//   caused comes before its answer: `playback` before the answer to `play`, `waiting` before the answer to `cancel`.
// - The requests of one window are answered in the order they were asked, refusals too. An edit is answered when it's accepted
//   or refused, not when it's heard. If another one takes long, its answer says that it has begun, so it never holds up the rest.
//   Only those that wait for the disk are different: `save`, for a second at most, and `songs`, `open_song`, `new_song`, `recent_songs`, `free_name` and `your_name`, for
//   30 at most. Later requests are answered before them. A window that comes back can get such an answer again. `export` is one
//   of these: it looks at the disk. So is `make_sample`, which records first, and
//   so are the three about saved racks.
// - When a connection breaks, nothing is sent again by itself. A new one starts from `hello`. Before dawai answers with
//   `back`, it closes the window's old connection and takes nothing more from it.
//
// Order doesn't matter in the lists here: put a new name on a line of its own, before the first that follows it in the
// alphabet, not at the end, where two changes clash.
import type { Edit, Id, Kind, Kinds, Past, Settings, Thing, Value } from "./records.ts";

/** Goes up when a message changes so that the other side would get it wrong. Most additions don't need that: a field that a
 *  side doesn't know is left alone, and so is an `is` that the window doesn't know. A request that dawai doesn't know is
 *  refused, never ignored. */
export const VERSION = 1;

// The window to dawai.

/** `secret`: from the line in running.json. `back`: this window was connected before. It says to which `run` of
 *  dawai, what it was called there, and the last request it got an answer to. */
export interface WindowHello { is: "hello"; version: number; secret: string; back?: { run: string; window: string; answered: number } }

/** A new thing's name until it has an id. The window makes it up, and it's only good within one request. */
export type MadeUp = `?${string}`;
export type Ref = Id | MadeUp;
/** One thing to do in an edit. Without `now` the field is cleared, and a setting goes back to its start. Removing takes what's
 *  in it and what names it along. */
export type Step = { make: Thing<Kind, Ref> } | { set: Ref; field: string; now?: Value | { id: MadeUp } } | { remove: Ref } | Action;

/** Where a clip goes: on a track's timeline, as long as it was if `for` isn't said, or in the grid. There `free` is the first
 *  row where the track has no clip, or a new one if there's none. */
export type To = { in: Ref; at: number; for?: number } | { in: Ref; row: Ref | "free" | "new" };
export interface PutNote { at: number; pitch: number; len: number; vel: number }
export interface PutPoint { at: number; value: Value; then: "hold" | "line" }
/** A larger thing to do. dawai works out what it comes to, and never the window: what's in the way makes way, by the rules in
 *  plan/song-format.md. It's done on the song as the steps before it left it.
 *
 *  - `as`: a made-up name for what it makes, for the steps after it. The answer has the id. For several copies it's a list, in
 *    the same order. What `put_mark` finds in that place already gets the name too.
 *  - During a drag none is sent. The window shows its own draft, and asks once, when it lets go: an action says how far to move
 *    something, so sent with every move it would add up.
 *  - A new track or row gets the next free name: `Bass 3` for a copy of `Bass 2`. A `name` that's given is taken if it's free. A
 *    clip keeps the name it's given, as a copy does.
 *  - `shape`: `with` is what the tool is set to. All of them in one edit take 5,000 notes at most.
 *  - `replace_stretch`: `within` makes few points of many, never further off than that share of the setting's range, from 0 to 1.
 *    `goes_on` is for recording a knob: the last value goes on, if only this edit's `group` has made that curve and nothing comes
 *    after it. If not, `came_back` in the answer has it.
 *  - `hold_switch`: `in` is the track and `is` the type of node. If the track has none, one is added last in its sound, called
 *    `name`. With several, `node` says which. `as` is the node. */
export type Action =
  | ({ do: "put_mark"; as?: MadeUp } & ({ kind: "tempo" } & Kinds["tempo"] | { kind: "signature" } & Kinds["signature"] | { kind: "section" } & Kinds["section"]))
  | { do: "move_marks"; moves: { id: Ref; at: number }[] } // of tempos, signatures and sections
  | { do: "put_clip"; as?: MadeUp; name: string; loop: number; from: number; notes: PutNote[]; curves?: { node: Ref; setting: string; points: PutPoint[] }[]; top?: number; bottom?: number; to: To }
  | { do: "move_clips"; moves: { id: Ref; to: To }[] }
  | { do: "copy_clips"; as?: MadeUp[]; copies: { id: Ref; to: To }[] }
  | { do: "trim_clip"; id: Ref; at: number; until: number }
  | { do: "split_clip"; as?: MadeUp; id: Ref; at: number } // `as` is the second part
  | { do: "double_loop"; id: Ref } // its loop is twice as long, and the second half a copy of the first. `past_end` in the answer says what went for it
  | { do: "clear"; tracks: Ref[]; from: number; until: number }
  // `copied` in the answer says which clips it made. `along`: which of the song's own automation comes too.
  // Without it that's none, `tracks` is what's on these tracks, and `song` is all of it, also Master's and the macros'. `fills` as
  // for `insert_bars`: they're pressed again where a copy would join them to others.
  | { do: "copy_bars"; tracks: Ref[]; from: number; until: number; to: number; along?: "none" | "tracks" | "song"; fills?: Held[] }
  // Bars for the whole song, at bar lines: all that comes after moves along, but not the Clips grid. `long` is whole bars of the
  // signature before the place. `fills`: the switches that are held for a moment. They're never held in the empty bars.
  | { do: "insert_bars"; at: number; long: number; fills?: Held[] }
  | { do: "remove_bars"; from: number; until: number; fills?: Held[] }
  | { do: "add_track"; as?: MadeUp; name?: string; colour?: number; after?: Ref }
  // A sound of dawai's list (`sound`), or a recording of the song (`sample`), on the track `to` if that has no sound, else
  // it's refused. Without `to`, on a new track at the end. `as` is the track either way. An effect's id goes last on `to`,
  // which has to be there, whatever that track has, and `as` is the new node. `instead`: in place of the sound that `to` has,
  // and not for an effect. It goes into what that went into, so the clips and the effects stay. A drum then plays only its own note. What only belonged to the old
  // sound goes with it, and is among what's gone in the change.
  // `saved`: a rack from the list of saved ones, by its number. This window has said hello with it on a connection of its own, has
  // got `read` there, and that's open still: see `HelloRack`. It comes unpinned and with its own copy of everything, and one with
  // effects goes last on `to`, as an effect does. `as` is the new rack, whatever is in it, so a `move_rack` after this can put it
  // in an exact place. On a track with a sound, an instrument needs `instead`. Then every rack that a source of the old sound is in goes with
  // all in it, but for what another track's sound goes through, and if that rack came in louder it's turned down: `turned_down` in the outcome says by how much.
  | { do: "add_sound"; as?: MadeUp; sound?: string; sample?: Ref; saved?: number; to?: Ref; instead?: true }
  // One node, by what it has in `is`, added by hand: `in` a track or a Notes box, or `after` a node. A source on a track,
  // not in a box, gets a Notes box round it. dawai picks a starting level that isn't much louder than what's there. `as` is the
  // node.
  | ({ do: "add_node"; as?: MadeUp; is: string } & ({ in: Ref; after?: never } | { after: Ref; in?: never }))
  // The sound file that this window has just brought, as a recording of the song's. `file` is what `read` gave, and its connection
  // has to be open still. dawai knows the rest. If the song has that recording already, `as` is the sample that's there.
  | { do: "add_sample"; as?: MadeUp; file: string }
  | { do: "copy_track"; as?: MadeUp; id: Ref; name?: string; colour?: number }
  // A new way from the track `from` to the track `to`, or to `main`, which is Master. Without `level`, `main` gets the plain
  // cable every new track has, and another track a send at 0 dB. Refused as `in_the_way`, with the cable as `id`, if the track
  // goes there already. `as` is the `feed`, and there's none with the plain cable.
  | { do: "send"; as?: MadeUp; from: Ref; to: Ref; level?: number; tap?: "after" | "before" }
  | { do: "swap_node"; id: Ref; is: string } // another node in its place. What fits stays, `cleared` in the outcome says what didn't
  | { do: "take_out"; id: Ref } // a node: the sound on either side of it is joined up
  | { do: "copy_node"; as?: MadeUp; id: Ref; in?: Ref } // an effect right after it, anything else beside it. `in`: instead last in this rack, of its own track
  | ({ do: "move_node"; id: Ref } & ({ in: Ref; after?: never } | { after: Ref; in?: never })) // on its track, into a box, a rack or out of one, or an effect or a Notes box to another track. `cleared` in the outcome says what couldn't come: cables, and curves in clips of the old track. On another track a taken name gets a number, and a box beside another source comes in no louder than a new one, or than it was if that's known: `turned_down` in the outcome says by how much
  // Racks, in plain words "Racks" in plan/song-format.md. A rack's name is set by a plain step, and so is `pinned` on a macro in
  // one, cleared to unpin it. Nothing else of racks is. `add_node` and `move_node` take a rack in `in`, or in `after`.
  | { do: "group"; as?: MadeUp; nodes: Ref[]; name?: string } // neighbours on one track. LFOs and the like that move only them come along
  | { do: "ungroup"; id: Ref } // the devices stay
  | { do: "switch_rack"; id: Ref; on: boolean } // all of it off, or on again. Each device's own switch stays
  | { do: "add_macro"; as?: MadeUp; in: Ref; name?: string } // in this rack, moving nothing yet
  | { do: "take_out_rack"; id: Ref } // with all in it: the sound on either side is joined up
  | ({ do: "move_rack"; id: Ref } & ({ in: Ref; after?: never } | { after: Ref; in?: never })) // `in` a track, or `after` a device or a rack. `cleared` and `turned_down` as for `move_node`
  | ({ do: "copy_rack"; as?: MadeUp; id: Ref; name?: string } & ({ in?: Ref; after?: never } | { after?: Ref; in?: never })) // without either, right after it
  | { do: "reorder"; id: Ref; place: "first" | "last" | { after: Ref } } // a track or a row
  // Notes. Their times are the clip's own, from its start, and `in` is the clip.
  | { do: "put_notes"; in: Ref; notes: PutNote[] } // one where there's a note already gives that its length and velocity
  | { do: "move_notes"; moves: { id: Ref; at: number; pitch: number }[] } // each in its clip. What else is there makes way
  | { do: "move_row"; settings: { id: Ref; field: string }[]; to: number } // a drum to another note, with its hits. `settings`: all that say which note it's on
  | { do: "shape"; in: Ref; tool: string; with?: Settings; notes?: Ref[]; from?: number; until?: number } // a note tool, on these notes, or on those that start in a stretch, or without either on all
  // Curves. `in` is the clip, and without it it's the song's own.
  | ({ do: "put_points"; as?: MadeUp; points: PutPoint[]; jump?: true } & OfCurve) // `as` is the curve. `jump`: one put on another makes a jump with it, and doesn't take its place
  | { do: "move_points"; moves: { id: Ref; at: number; value: Value }[]; jump?: true } // `jump` only counts for one point by itself
  | { do: "remove_points"; ids: Ref[] } // and the curve, with its last one
  | ({ do: "replace_stretch"; as?: MadeUp; from: number; until: number; points: PutPoint[]; within?: number; goes_on?: true } & OfCurve)
  // Holding a switch for a stretch of the song, such as a stutter for a fill. `with` is what else is set while it's held.
  | { do: "hold_switch"; as?: MadeUp; in: Ref; node?: Ref; is: string; name: string; switch: string; with?: Settings; from: number; until: number }
  | ({ do: "let_go" } & Holding) // there. The node stays
  | ({ do: "move_held"; to: number } & Holding)
  | ({ do: "resize_held"; to: { from: number; until: number } } & Holding)
  | { do: "cut_held"; node: Ref; switch: string; at: number }; // it's pressed again there
/** Which curve. */
export interface OfCurve { node: Ref; setting: string; in?: Ref }
/** What's held, and where. `with` has the names of what else is set. */
export interface Holding extends Held { from: number; until: number }
export interface Held { node: Ref; switch: string; with?: string[] }

/** What can be asked for. All steps of an edit are done, or none. `group`: edits with the same one are undone together. The
 *  window makes it up, and dawai keeps those of different windows apart. `again`: everything the group has done is taken back
 *  first, so the steps work from the song as it was before it. It's still one change in that group. It's refused if someone has
 *  changed the same thing since, which can be the person's own later edit: `causes` says who, and which change. Without such a
 *  group, or once it was undone, it's its first edit. */
export interface Asks {
  edit: { steps: Step[] } & ({ group?: string; again?: never } | { group: string; again: true });
  /** A hand moves settings that are numbers, from 1 to 64 of them, each to its own value. They're heard at once, and it's no edit
   *  yet. Each drag has a `group` of its own, and each time `all` names all of its settings. Refused, and nothing moves, if one is
   *  in it twice or is no number.
   *
   *  A drag of one takes the setting from whoever has it, each time it moves. In a drag of several, one that another hand or a
   *  person's edit has taken since stays out until the drag is over, and so does one whose device is gone. The others go on. */
  turn: { group: string; all: (Turned & { now: number })[] };
  /** The hand is off, and this is one edit, without what somebody else has taken since. While recording, what goes into
   *  automation is one, and the rest another. `back`: it's to be as if the hand had never been there, and there's no edit. If the
   *  connection breaks before this, dawai does it by itself with the last value. If the drag then goes on, one undo takes back
   *  all of it, because it's the same `group`. */
  let_go: { group: string } & ({ all: (Turned & { now: number })[] } | { all: Turned[]; back: true });
  undo: { number: number }; // undoing an undo is a redo
  cancel: { number: number }; // of what's waiting
  /** Everything that agents have waiting or running ends, at once. It isn't a lock: what they ask for afterwards counts as
   *  always. The edits that are cancelled go in one change, so one undo brings them all back. */
  stop_agents: object;
  /** It begins at the play marker, and clips that are launched begin at their top with it. If the song would stop right there,
   *  because the marker is at its end or after it, it begins at its start. Bars that go round there or a launched clip keep it
   *  going. `going_on`: from where it stands instead, and launched clips where they were. If it would stop right there again, it
   *  begins at the play marker. While the song plays, neither does anything. Right after dawai has opened, this and a `launch` are
   *  answered only once the sound device is open, or after 3 seconds. A `pause` meanwhile takes them back. */
  play: { going_on?: true };
  /** The play marker goes here, in quarter notes. It never moves the playhead or the music, also while the song stands still: for
   *  that, `jump` too. It's no edit. A `loop` with bars moves it by itself. */
  play_marker: { at: number };
  pause: object; // what still rings goes on
  jump: { at: number };
  /** In quarter notes, out to whole bars. It starts at once if the song is in them, and otherwise on the next bar line, or at once
   *  while nothing plays: then the song stays where it is. It stays on until somebody turns it off, also with the song outside it.
   *  `off` keeps the bars, for `on`. With `from` and `to` the play marker goes to the first of the bars at once. */
  loop: { from: number; to: number } | { set: "on" | "off" | "remove" };
  /** A clip of the grid plays round and round on its track, in place of what the track played, or every clip of a row does.
   *  While the song plays it begins on the next bar line, unless `when` says another moment. While nothing plays it starts the
   *  music, from the start of the bar the play marker is in, by the same rules as `play`, and clips that are launched already
   *  begin at their top with it. That counts as the person's Play. */
  launch: ({ clip: Id } | { row: Id }) & { when?: Moment };
  /** A track plays nothing, neither its timeline nor a clip, or `all` of them do. On the next bar line while the song plays,
   *  unless `when` says another moment, and at once while nothing plays. The music goes on: `pause` stops that. */
  stop: (({ track: Id } | { all: true }) & { when?: Moment }) | { player: Id };
  /** A player starts, on the next bar line while the song plays, and waits for Play while nothing does. `stop` with a `player`
   *  stops it at once. Neither is an edit. */
  start: { player: Id };
  /** "Back to the song": a track follows its timeline again, or `all` that don't. Its moment is as for `stop`. */
  back: ({ track: Id } | { all: true }) & { when?: Moment };
  /** Only soloed tracks are heard, with what they send to and what's sent to them. It's now, also while the song plays,
   *  unless `when` says another moment. */
  solo: { track: Id; when?: Moment };
  /** A track isn't soloed any more, whoever soloed it, or `all` of them. Its moment is as for `solo`. */
  unsolo: ({ track: Id } | { all: true }) & { when?: Moment };
  /** "Turn back on" and "Back to 35 %" for one setting, or with `all`, "Turn automation back on" for everything that's off,
   *  which leaves alone what a hand is on. What a ramp or a player does with it ends. It's now, unless it says another. */
  give_back: ({ set: Id; field: string } | { all: true }) & { when?: Moment };
  /** A setting that's a number goes from where it is to `to`, in its own unit, evenly over so many whole bars, and stays there.
   *  It begins on the next bar line, unless `when` says another moment. While nothing plays it waits for Play. It's performing,
   *  as an agent's ramp is: a waiting one is cancelled with `cancel`, and a hand on the setting ends it. */
  ramp: { set: Id; field: string; to: number; bars: number; when?: Moment };
  /** A ramp that's under way ends where it is, at once, whoever started it: a setting's, or the tempo's. With none under way
   *  nothing changes, and that's no refusal, unless someone else's hand is on the setting. */
  stop_ramp: { set: Id; field: string } | { tempo: true };
  /** One that's in `failed` gets one more try, at once and from nothing. For a track, everything on it that failed. While nothing
   *  plays this does nothing: the next Play tries them all. One that isn't failed any more, or is gone, is no refusal. How it goes, `failed` says. */
  restart: { node: Id };
  /** A person's hand has the tempo here now, in quarter notes a minute: one for every step of a drag, which dawai glides
   *  between. It's never an edit. While the song is stopped, what still rings follows. */
  turn_tempo: { now: number };
  /** The hand is off, and the tempo stays. dawai lets go by itself for a window that goes away. */
  let_go_tempo: object;
  /** The song's own tempos count again, after a short glide. It's at once, and ends a ramp. Refused under someone else's hand. */
  give_tempo_back: object;
  /** From `on` to `off`, what a person sets a knob to while the song plays is written into its automation, from the moment it's taken.
   *  That's no edit until the knob is let go. An `edit` that only sets such settings is a knob taken and let go at once, and is
   *  answered with the change that wrote it. One at a time for all windows, and it goes off by itself when the last window goes,
   *  another song is opened, or what it wrote is undone. The answer to `off` has `recorded`, and if that isn't empty,
   *  the number of a change whose undo takes back all of it. Off when it's off already is fine. */
  record: { set: "on" | "off" };
  /** A person presses a key: this note is heard now through its track, also while the song is stopped, which then stays where it is. It's
   *  never in the song, the log or undo. `pitch` is 0 to 127, where 60 is middle C, and `velocity` 1 to 127. `note` is a whole number of the window's own.
   *  It's held until `let_go_note` with that number, until the person pauses, or for 30 seconds at most, and dawai lets go by itself for a window that goes away.
   *  The answer has `silent` if it's known that nobody hears it. */
  try_note: { track: Id; pitch: number; velocity: number; note: number };
  /** The same through a sound that isn't in the song: `sound` is an id from the list that `add_sound` takes, or `sample` a recording of
   *  the song's, or one slice of it, which plays up to the next cut, or `in_folder` a sound in a folder that a person picked, by the
   *  number its row has, or `saved` a rack that's saved for every song, by its number in `racks`. One of the four. It's as loud as it would be once it's added, and a solo doesn't silence it. Without `pitch` it's played on the note it's made for,
   *  such as a drum's, and else on middle C. `silent` is "not loaded" for a recording that dawai is still reading: that press isn't heard,
   *  and a later one is. One from a folder has to be read first, 30 seconds of it at most, so its answer can come later than
   *  others asked after it: once it's heard, or a `refused` that says why it can't be, never where it is. If it's let go or another
   *  is pressed before it's read, it isn't heard, and `silent` is "not loaded" too. Only for a dawai that has `folders` in
   *  `takes`. A saved rack goes the same way, and what it is now is played, softer than it would be once it's added if it's louder than
   *  dawai's own sounds. That note is held for 8 seconds and then rings out, for 10 more at most, so it can end while the key is still
   *  down. One of effects or with only controls is refused, and so is one that's `newer` or `unreadable`. Only for a
   *  dawai that has `change_racks` in `takes`. An effect is refused. `let_go_note` lets go of this one too, so the two share their numbers. */
  try_sound: { sound?: string; sample?: Id; in_folder?: number; saved?: number; pitch?: number; velocity: number; note: number };
  /** The key is up. If the note has ended already, that's fine too. */
  let_go_note: { note: number };
  /** A person's hand has Volume here now: how loud dawai is on this Mac, in dB from the song's own level, which is 0 and the
   *  loudest there is. Below -60 is off. It's never an edit, and nobody else can move it. Upward it's heard at 30 dB a second at
   *  most, and downward at once. A louder number than 0 is refused. */
  volume: { to: number | "off" };
  save: object; // dawai saves by itself. This is answered once everything is really on the disk
  /** The names of all songs, which are in the answer. It's read from the disk each time. One at a time for each window. */
  songs: object;
  /** Another song in place of this one, for every window and agent: one by its name in `songs`, or a new, empty one. This one is
   *  saved first, and the other is paused. When it works there's no answer. Every connection is cut instead, and each window
   *  comes back to the other song, with another `run`. If it's refused, this one stays open. For all windows together only one
   *  of these is on its way at a time.
   *
   *  The rest is only for a dawai that has `songs_anywhere` in `takes`. `song`: by its number, wherever it is. `instead`, for
   *  "Find it…": once it's open, it takes that one's place among `recent_songs`. Refused with `why`: `not_there`, `only_online`
   *  (the Mac doesn't have all of it, and dawai fetches nothing), `in_use` (another dawai has it open), `newer`, `damaged`,
   *  `not_allowed` or `failed`. `at`: the folder for a new one. Without it, it's the one a person last made a song in, or the
   *  songs folder if that isn't there. One that's named and isn't there is refused with `why`, as above, and never made. If
   *  it's about the name, `field` is "name" and there's no `why`.
   *
   *  `version`: opens it at that one of its versions. The song is opened first, as any, and then the version, as `open_version` does.
   *  `at_version` in the new `hello` says how that went: if the version can't be opened, the song is open as it was last. For the song
   *  that's open it's `open_version`. Only for a dawai that has `inside_songs` in `takes`. */
  open_song: { name: string } | { song: number; instead?: number; version?: number };
  new_song: { name: string; at?: InFolder };
  /** The songs that were open last, the newest first, 10 at most, with the open one, and the folder that a person last made a song
   *  in. The answer has both in `recent_songs`. Nothing of it was looked up on a disk, so a song in it may be gone. */
  recent_songs: object;
  /** A name for the field that comes filled in. Ask when it opens, and again for each other folder. Without `at` it's the folder
   *  used last. `new`: "New song", or "New song 2" if that's taken there. `save_as`: the open song's name with the next free number,
   *  also in another folder, so that two songs don't get one name by accident. The answer has it in `free_name`. It's only a
   *  proposal: by the time Enter is pressed the name can be taken, and is then refused as any other. It looks at the disk, so show
   *  the field at once, and never put the answer over what somebody has typed. Refused with `why` as `open_song` is, if the folder
   *  can't be read. */
  free_name: { for: "new" | "save_as"; at?: InFolder };
  /** "Save as", as agents' `copy` does it: the person goes on in a new song with everything brought along, and this one stays as it was. The music plays
   *  on, and there's no new `hello`: the new name comes as a change, `song_number`, and `song_in` if the folder is another. `at` and what's
   *  refused are as for `new_song`. While recordings are copied, `saving_as` says how far they are. The answer comes at the end,
   *  and `left_out` names the recordings and versions that couldn't come along. Only for a dawai that has
   *  `save_as` in `takes`, as the next. */
  save_as: { name: string; at?: InFolder };
  /** Stops a `save_as` that's still copying, and leaves nothing of the new song. Its `save_as` is then refused. */
  stop_save_as: object;
  /** A version of the song as it is now. Without `name` the window calls it by its number, "Version 4". The answer has its
   *  number in `version`, and `same` if nothing had changed and that one already has it. If it can't be written it's
   *  `refused`. The new `versions` comes before the answer. Only for a dawai that has `versions` in `takes`, as the next. */
  new_version: { name?: string };
  /** An empty `name` takes the name away. */
  name_version: { version: number; name: string };
  /** Puts what's in that version into the song, all but the song's name, as one change: `change` in the answer is the one to
   *  undo. Work that was in no version yet was made one first, and `made_version` is its number. What's new in the song comes as any
   *  change does. If it can't be opened it's `refused`. Only for a dawai that has `open_versions` in `takes`. */
  open_version: { version: number };
  address: object; // where agents connect. It has the key in it, so it's only ever in the answer to this and to `new_key`
  /** Another key for agents, answered like `address` once it's saved and counts. From then on the old one lets nobody in, but what
   *  agents have waiting or running carries on. If it's refused, the old one still counts. One at a time for all windows. */
  new_key: object;
  /** The name that goes with the person's songs: 80 characters at most, on one line. Their id stays. It's written with dawai's own
   *  files first, then in the song that's open, and others get it when they're next opened. Every window hears the new `your_name`
   *  before the answer, which has nothing in it. The name they have already is answered the same, and nothing is told. If it's
   *  refused, the old one stands. `field` is "name" if the name itself is wrong, such as an empty one, and is left out if it
   *  couldn't be written. One at a time for all windows. */
  your_name: { name: string };
  /** The search agents have. `for` is what was typed, 80 characters at most. Without `kind` it's for everything. The answer
   *  has at most 50 instruments (`sound`s among them), 50 effects, 50 samples and 50 of the rest. */
  find: { for: string; kind?: FoundKind };
  /** Older lines for History than those in `whole`: the newest 200 from before the change `before`, which is the oldest that the
   *  window has, or the newest there are without it. With `who`, by their id, only theirs. The answer has them in `older`. */
  older: { before?: number; who?: string };
  /** What a Keep would do. Nothing changes, and no number is used. */
  would_keep: Keeping;
  /** Makes clips of the bars that were heard. It's one edit, answered like one. */
  keep: Keeping;
  /** "Keep as notes": what this player gave for its last full loop becomes the notes of the clip it's on, and it stops at the same
   *  moment. It's one edit, answered like one, and undoing it doesn't start the player again. Without a `number` the clip had
   *  those notes already, and it only stopped. Refused if it isn't on a clip, or hasn't finished a loop. */
  keep_notes: { player: Id };
  /** A WAV file of the song, or a folder with a file for each track (`stems`), made as agents' `export` makes it: into
   *  `Exports` in the songs folder, or into `folder`, the number of one that was picked for exports. Never over anything that's there: if its name is taken it gets a number. `bars`: by their
   *  numbers, all of the last one too, and without it the whole song. Without `name` it's called after the song. The answer
   *  comes once it's taken on, and has its `export`, which is in `exports` by then. If it's refused because of the name or the
   *  bars, `field` says so. If dawai doesn't know the folder, such as after it was started again, `why` is `not_there` and `field`
   *  is "folder". One that's gone, full or not allowed is no refusal: the export fails, in `exports`. dawai never makes a picked
   *  folder. One at a time for each window, until it's answered. */
  export: { depth: Depth; rate: 44100 | 48000; name?: string; bars?: Bars; stems?: true; folder?: number };
  /** Stops one that waits or is going, whoever asked for it, and nothing of it is left. One that has ended stays
   *  as it is, and that's no refusal: `exports` says how it ended. One that isn't in `exports` is refused with `not_there`. */
  cancel_export: { export: number };
  /** Shows the file, or the folder of stems, in Finder on this Mac. Only by its number: neither side ever says where it is. It's
   *  answered once Finder has it. Refused if it isn't done, isn't in `exports`, or has been moved or deleted since. One at a
   *  time for each window. */
  show_export: { export: number };
  /** "Turn into a sample": these bars of a track, or of what comes out of one node on it (`of`), are recorded as agents' `render`
   *  records them, and become a new sample. A clip or a row of the grid takes no `bars`: it's recorded once round, from silence. It's one edit. The answer comes once the sample is in the song, up to 30 seconds
   *  later, after its change: `number` is that change, `sample` the sample, and `notes` what there is to say of it, such as that it's almost silent.
   *  `tail`: what becomes of what still rings after them. Without it, it's cut there. One at a time for each window. */
  make_sample: { of: Id; bars?: Bars; tail?: Tail };
  /** Cuts a sample into slices, as agents' `set` of its `slices` does: so many equal parts, 2 to 64, or at its hits. A slice
   *  that's still at the same place stays, and what played one that's gone goes with it. It's one edit of the person's. The answer
   *  comes after its change, as for `make_sample`, with its `number`, `sample` and `notes`, which only says if there were more
   *  hits than slices. What was removed or emptied is in the change's own `did`. No hits, or already cut there, is a refusal.
   *  One at a time for each window. */
  cut: { sample: Id; into: number | "hits" };
  /** "Save to browser": this rack as it is in the song now, for every song. It's no edit. The answer comes once it's on the disk
   *  with its recordings, after the `racks` that has it. It has `saved`, its number there, and the `name` it got. If that name was
   *  taken it got another one, and `beside` is the number of the one that has it. **That one can be `newer` or `unreadable`:** its row
   *  in `racks` says so, and then it can't be replaced. `without`: what it was connected to in this song and is saved without. */
  save_rack: { id: Id };
  /** Takes one out of the list, also one that can't be used. Songs keep their copies. It's no edit. The new `racks` comes before the
   *  answer. */
  remove_rack: { saved: number };
  /** Puts back one that was removed or replaced, just as it was and with its number. That works until dawai stops. If another has
   *  its name by now, both are listed. But one that replaced it, and still has the name it got by that, goes back to the name it
   *  had before, or to the next free number if that's taken by now. */
  bring_back_rack: { saved: number };
  /** Gives one another name. If another has that name, also in other capitals, it's `refused` with `field` "name", and `beside` is the
   *  number of the one that has it. One that's `newer` or `unreadable` is refused too. Songs that use it don't change, and it's no
   *  edit. The new `racks` comes before the answer. Only for a dawai that has `change_racks` in `takes`: it can do this, replace one
   *  and play one. */
  rename_rack: { saved: number; name: string };
  /** `saved` takes the name of `beside`, and that one goes out of the list. They're the two numbers from the answer to `save_rack`.
   *  `bring_back_rack` with the number of the one that went undoes all of it. Refused if one of them isn't there any more, or is `newer` or
   *  `unreadable`. The rest is as for `rename_rack`. */
  replace_rack: { saved: number; beside: number };
  /** Measures the song as it's written now, beside whatever plays: what agents' `hear` finds for the same bars. `song`: up to the
   *  bar in which the last clip ends. `4 bars`: from the start of the bar where the song is heard. It takes the place of the one
   *  before, whichever window asked for that. The answer comes at once and has its number, `measuring`. */
  measure: { what: "song" | "4 bars" | "push" };
  /** Sets the push that was found, as one edit that slides there as a knob does. `push`, above, only finds it: how far to turn up
   *  the box in `louder`, so that the whole song is as loud as its `aim`. It's refused if it was cancelled or isn't the one there
   *  is, if the song has changed since it was asked for, or if something else has the setting. The answer has no `number` if it
   *  was there already. */
  set_push: { measuring: number };
  /** Stops it. One that has ended stays as it is, and that's no refusal. But a push that was found can't be set after this. If it
   *  isn't the one there is, it's refused with `not_there`. */
  cancel_measure: { measuring: number };
}
/** Where a new song goes: the number of a folder that was picked for it, or that `recent_songs` gave, or one in Files, as in `rows`. */
export type InFolder = { save_in: number } | { folder: number; in?: number };
/** It rings on and the sample is longer, or it's folded onto the start, so that a loop keeps its echo. */
export type Tail = "keep" | "wrap";
/** Which bars of what was heard: the last so many. `at`: the bar line of the song where they go, in quarter notes. Without it
 *  it's where they were heard. Then either `of`, to keep these instead of what the keep with that change number did, from its
 *  press, or `moment`: the running time of the press, as an answer gave it. Without both, the press is now. A moment counts
 *  only in the same `run`, since the running clock begins again with dawai. `newest`: `bars` counts back from the last bar
 *  line, also if something goes round. */
export type Keeping = { bars: number; at?: number; newest?: true } & ({ of?: number; moment?: never } | { of?: never; moment?: number });
/** `sound`: one that comes with dawai and is made of several nodes. Its id is in the list of `sounds`. */
export type FoundKind = "node" | "note tool" | "sample" | "sound";
/** Something a search found. `about` is what it does, which a sample doesn't say. `by`: the settings it was found by. */
export interface Found { is: FoundKind; id: string; name: string; about?: string; by?: string[] }
/** When a launch, a stop, a way back or a solo happens, counted from when it's asked. `loop`: when the longest thing that goes round
 *  begins again. */
export type Moment = "now" | "beat" | "bar" | "4 bars" | "loop";
export interface Turned { set: Id; field: string }
export type Depth = "16-bit" | "24-bit" | "32-bit float";
/** The numbers of the first bar and the last, which can be the same. The song begins with bar 1. */
export interface Bars { first: number; last: number }
export type AskName = keyof Asks;
/** `ask`: a number of the window's own, one higher each time. */
export type Ask = { [A in AskName]: { is: A; ask: number } & Asks[A] }[AskName];

/** What the person has chosen in this window, by ids of one kind: notes, clips, tracks or a node. With `from` and `to` it's these
 *  bars of the tracks. With no ids nothing is chosen. It's for agents to be told, so that they know what "this" is, and nothing else
 *  comes of it: it isn't saved, and no other window hears of it. dawai has what a window said last, until that one's connection
 *  ends. It has no `ask`, as nothing is answered: an id that dawai doesn't know is left out. Only for a dawai
 *  that has `chosen` in `takes`. */
export interface Chose { is: "chosen"; ids: Id[]; from?: number; to?: number }

/** The person is at this window: it has the focus as it connects, or gets it, or they press something in it. Not again within 30
 *  seconds. While the song stands still dawai then has the sound device open, on silence, so that Play is heard at once. It's no
 *  press, and lets nothing be heard. It has no `ask`, as nothing is answered. Only for a dawai that has `here` in `takes`. */
export interface Here { is: "here" }

/** The nodes whose numbers this window shows now, by their `shows`, or that have a setting in sight that a cable moves: only those in sight, and none while the window is hidden. It holds
 *  until the next one or until the connection ends, so say it again after every `hello`. What they show then comes in `readings`,
 *  beside the levels, and where cables have their settings in `swings`. A track's level and pan, and a send's, are settings of a
 *  node like any other, so ask for that node. At most 64: what's over that is left out. An id that isn't there, or shows nothing, is passed over, and counts
 *  once it does. It has no `ask`, as nothing is answered. Only for a dawai that has `readings` in `takes`, and `swings` for those. */
export interface Watches { is: "watches"; nodes: Id[] }

// dawai to the window.

/** `version` is always first looked at: if it's another one, dawai has to be opened again and nothing else here counts.
 *  `run` is new for each song that's opened, and so each time dawai starts too. `started` only
 *  changes when dawai starts, and is only there for what the window says. `opened_by`: who opened this song in place of another, "You" for the
 *  person at this Mac. `before`: that other one, by its name in `songs`. `notes`: what was wrong with this song when it was opened
 *  and isn't in `troubles`, in sentences for a person. It's the same each time a window comes to this `run`. `window` is this window's name, to come back with. `you` is who its edits are by.
 *  `song`: this song's number. Every song has one, wherever it's listed, and it's the same until dawai stops. Left out by a dawai
 *  from before `songs_anywhere`. `takes`: what can be asked for. The rest is off. `back`: it was connected before, and `until` is the last request that
 *  got here. Any later one was never made. It's left out if this is another run, or if too many answers were missed. */
export interface Hello { is: "hello"; version: number; run: string; started: string; song?: number; opened_by?: string; before?: string; notes?: string[]; window: string; you: string; takes: string[]; back?: { until: number }; at_version?: AtVersion }
/** How opening this song at one of its versions went. It's only there after such an `open_song`, and like `notes` it's the same each
 *  time a window comes to this `run`. `change` is the one to undo, and it's left out if the song was the same as that version already.
 *  `made_version`: what the work until then became, if it was in no version. With `why` the song is open as it was last, and
 *  nothing in it has changed. */
export type AtVersion = { version: number; change?: number; made_version?: number } | { version: number; why: "not_there" | "newer" | "damaged" | "failed" };

/** Instead of `hello`, and then the connection closes. */
export interface No { is: "no"; version: number; wrong: string; fix: string }

/** `semitones`: by pitch, as for Hz. `times`: twice as long is as far as half as long. `never`: it can only be set. A number is then a whole one. */
export type Moves = "semitones" | "times" | "evenly" | "never";
export type Unit = "hz" | "semitones" | "db" | "level" | "percent" | "ms" | "beats" | "ratio" | "count" | "pitch" | "choice" | "switch" | "sample" | "text";
export interface SettingInfo {
  id: string;
  name: string;
  help: string;
  unit: Unit;
  moves: Moves;
  low?: number; // neither for a choice, a switch, a recording or words
  high?: number;
  start?: Value; // none for a recording that isn't chosen yet
  amount?: { low: number; high: number }; // how far a cable may move it, as a cable's `amount` is written. None if nothing can
  choices?: string[];
  fast: boolean; // a sound can move it
  automates: boolean;
}
export interface NodeInfo {
  id: string; // what a node has in `is`
  name: string;
  about: string;
  inputs: string[]; // what a sound can go into
  notes: boolean; // it plays notes
  gives: "sound" | "control";
  once: boolean; // not for each note, so it can't go in a Notes box
  holds: boolean; // others go in it
  settings: SettingInfo[];
  list?: { id: string; help: string; each: SettingInfo[] };
  shows?: { id: string; help: string; unit: Unit; low: number; high: number }[]; // see `watches`. A number outside the range is drawn at its end
  add?: string; // `add_node` takes it, and these are the words for its row
}
/** What `shape` can use. A setting starts at its `start` each time a panel opens. */
export interface NoteTool {
  id: string; // what `shape` has in `tool`
  name: string;
  about: string;
  pitch: boolean; // it can move notes to another pitch, which in a step grid would be another sound
  settings: SettingInfo[];
  main?: string; // the id of its main setting, if it has one
  grid?: string; // the id of the one that's filled in from the Grid menu
}
/** One that `add_sound` takes, in the order a window lists them. First those that are one node, with its id, then those made of several. */
export interface SoundInfo { id: string; name: string; about: string; sort: "instrument" | "drum" | "effect" }
export interface NodeList { is: "nodes"; nodes: NodeInfo[]; note_tools: NoteTool[]; sounds: SoundInfo[] }

/** `is`, of an agent that has used dawai since dawai was started. `working`: a call of its runs, but not a "look" that waits.
 *  `here`: it called in the last ten minutes, or has something waiting or running. `quiet`: neither. Without it, the agent is
 *  from an earlier time, or an hour has gone by: it has a name in what's happened, and isn't shown as here. `old_key`: it has called, but not since the person made a new
 *  key, so it can't until its app has that. */
export interface Someone { id: string; name: string; person: boolean; is?: "working" | "here" | "quiet"; old_key?: true }

/** What's waiting to land, the next one first. What's undone already is in it until its moment, and says so: it may be heard
 *  until its undo lands. The undo has a line of its own. What was cancelled isn't in it, and nor is what has nothing left to do,
 *  because it's heard already or was changed again since. */
export interface Waiting {
  number: number;
  who: string;
  title: string;
  tracks: Id[];
  cue: boolean; // not an edit
  asked: string; // `now`, `beat`, `bar`, `4 bars`, `loop` or `bar 33`
  lands?: Place; // not if its moment isn't known, or has come
  ramp_ends?: number; // only with `lands`: where its ramp ends, as `ends` in `Taken`. Of several it's the last end
  not_while_looping?: true; // it's for a bar that the song doesn't get to while some bars go round
  after_the_end?: true; // the song stops at its end before it gets to this one's moment. While nothing plays: once it does
  held: boolean; // its moment has come, and it lands as soon as what it needs is there
  needs: number[]; // what has to land first
  loading: string[]; // the recordings it waits for
  undone_by?: { number: number; who: string }; // the change that undid it, which can be out of the list already. Not once that's undone too
  worked_out?: false; // it isn't known yet what it waits for, so `needs` and `loading` don't say. The list comes again soon
  makes?: Id[]; // what will be new once it has landed. The notes of a new clip aren't in it
  does?: Does[]; // only a cue has it: what it will still do to what tracks play, one for each track. `who` asked for all of them
}
/** A clip that will be launched, on the track it's in. A track that will play nothing. Or one that will follow its timeline
 *  again, or `all` that don't. */
export type Does = { launch: Id } | { stop: Id } | { back: Id | "all" };

/** What a track plays in place of its timeline: a clip of the grid, round and round, or nothing. A track that isn't in the
 *  list follows its timeline. `by` asked for it. `at`: where the song was when it began. `since`: how much had been played in
 *  all when the clip began. So where the clip is now is its `from`, plus the `running` of now less `since`, round its `loop`.
 *  `gone`: the clip isn't on that track any more, so the track is silent. If that's undone, it plays on in step. */
export type Plays = { track: Id; by: string; at: number } & ({ clip: Id; since: number; gone?: true } | { nothing: true });

/** In quarter notes. `at` is where in the song. `running` is how much has been played in all, which never goes back. */
export interface Place { at: number; running: number }
/** `back`: while some bars go round, the song goes back to there once this much has been played in all.
 *  `tempo`: what's heard, in quarter notes a minute, while someone has moved it. The song's own tempos count for nothing then. */
export interface Playing extends Place { back?: Place; tempo?: number }

/** The bars that go round, or did, in quarter notes: the start of the first one, and the end of the last. There's one loop for
 *  everyone, and it isn't in the song. `by` chose them. `switched_by` last turned it on or off, or nobody: it went off because it's
 *  too short to go round at a new tempo. `waiting`: another one that starts later. Then it's in what's waiting too, by its `number`. */
export interface Looping {
  now?: { from: number; to: number; on: boolean; by: string; switched_by?: string };
  waiting?: { number: number; from: number; to: number; who: string; lands?: Place };
}
/** One of the next 8 bars as they'll be heard, with everything that's waiting. The one that's playing isn't in it, unless it begins
 *  right here. There are fewer if the song stops before. `long`: all of the bar, in quarter notes, though less of it is heard if the song goes elsewhere before its
 *  end. `goes`: it doesn't follow the one before, because the song goes back right there, or elsewhere. `waits`: and that only
 *  happens because of something that's still waiting. */
export interface NextBar { bar: number; long: number; running: number; goes?: true; waits?: true }

/** Where Play begins, in quarter notes. There's one for everyone, and it isn't in the song: after a song is opened it's at the
 *  start. Only a person moves it, and it goes along when bars go in or out before it. It can be after the song's end. */
export interface PlayMarker { at: number }

/** `turn` goes up with every play, pause and jump. `unheard`: something was changed that's only heard from the next Play.
 *  `heard`: it comes out of the speakers. That's so while it plays, whoever started it, unless dawai is muted or has no sound device.
 *  `by`: who started it, while it plays, if that's known. `stopped_by`: the agent that stopped it, while it stands still because of that.
 *  `stopped`: it came to its end and stopped there by itself, and nobody has played it since. */
export interface Playback { playing: boolean; turn: number; place: Playing; unheard: boolean; heard?: boolean; by?: string; stopped_by?: string; stopped?: "ended" }
/** `never`: this dawai can't save, so all is gone when it stops. `failing`: it can't right now, and `why` is for a person. */
export type Saving = { saving: "never" } | { saving: "yes" } | { saving: "failing"; why: string };
/** What's wrong with a song that's open all the same. The window has the words. `end_lost`: the last changes are missing. `after`:
 *  when the last one that's there was made, in milliseconds since the start of 1970, if that's known. `history_lost`: none of the
 *  history can be read, so the song is as it was last written whole. `oldest_lost`: nothing is missing, but its oldest changes
 *  can't be undone. `cant_tell_who_has_it`: the disk can't say whether a song is open elsewhere. `nearly_full`: everything that
 *  was done is saved, and something else can't be written. It's the only one that can be over. `not_remembered`: the next time
 *  dawai may open another song. */
export type Trouble =
  | { what: "end_lost"; after?: number }
  | { what: "history_lost" }
  | { what: "oldest_lost" }
  | { what: "cant_tell_who_has_it" }
  | { what: "nearly_full" }
  | { what: "not_remembered" };

/** The Mac doesn't keep up with the song. `nearly`: it takes nearly all the time there is. `breaking`: the sound is breaking up.
 *  `not_the_song`: that too, but the song leaves more than half of the time. `tracks`: up to three that use the most, the largest
 *  first, Master too. None if the song isn't the reason, or as long as dawai doesn't know. */
export interface Busy { how: "nearly" | "breaking" | "not_the_song"; tracks: Id[] }

/** How loud a person hears it here. `moved`: since dawai started, which is always at -24. `muted`: dawai was started so, and the
 *  device gets silence whatever this is at. `no_sound`: this dawai has nothing to play on, and won't have. */
export interface Volume { db: number | "off"; moved?: true; muted?: true; no_sound?: true }

/** Everything, as it was after change `number`. `answers`: those this window hasn't had yet, refusals too. `happened`: the newest
 *  changes until then, oldest first, also from before dawai was started: as many as make 200 lines, and at most 1 MB of them. Of a
 *  group there's only the last, also in `undoes`. A dawai from before it could say so leaves it out. */
export interface Whole {
  is: "whole";
  number: number;
  song: Thing[];
  people: Someone[];
  waiting: Waiting[];
  plays: Plays[];
  loop?: Looping;
  play_marker?: PlayMarker; // a dawai from before it had one leaves it out
  solo?: Solo;
  bars?: NextBar[];
  playback: Playback;
  saving: Saving;
  troubles?: Trouble[];
  busy?: Busy | null;
  volume?: Volume;
  next: Next;
  moved: Moved[];
  taken: Taken[];
  recording?: Recording | null;
  tempo_taken?: TempoTaken | null;
  turned_on?: TurnedOn[];
  beside?: Beside[];
  given?: Given[];
  players?: PlayerNow[];
  keeps?: ChangeableKeep[];
  exports?: Exporting[];
  not_loaded?: NotLoaded[];
  failed?: Failed[];
  louder?: Louder | null;
  racks?: Racks | null;
  your_name?: string;
  song_in?: string | null;
  song_number?: number | null;
  measuring?: Measuring | FindingPush | null;
  happened?: { change: Past; tracks?: Id[]; together?: string }[];
  gone?: Partial<Record<Id, string>>;
  answers: (Answer | Refused)[];
}
/** Some lines of History, oldest first: 200 at most, and at most 1 MB unless one alone is longer. `happened` and `gone` are as in
 *  `whole`, but for what's undone. An undo is no line here. Each line says itself how it is now, also if that's newer than all of
 *  these: `undone` by which change and whose, or `redone` by which one. To undo that line again is to undo that one. Only an undo
 *  of what's too old to be known is a line. A group is one line, at its newest change, so none is in two pages.
 *
 *  A window can have the undo or the redo of one of these as a line of its own, "undid: …", because it didn't have what that was
 *  about. That one goes once these are here. `beside`: the lines that are no change and belong among these, of `who` only if that
 *  was asked. One that the window has already can come again, with the same `id`. `more`: there are older ones. */
export interface Older { happened: (NonNullable<Whole["happened"]>[number] & { undone?: { by: number; who: string }; redone?: number })[]; gone: Partial<Record<Id, string>>; beside: Beside[]; more?: true }
/** `tracks`: what it's about, Master too, whether it has landed or not. A dawai from before it could say so leaves it out.
 *  `answer`: only for the window that asked for it. `ids`: what its new things are called. `outcome`: what the edit did that
 *  isn't plain from the change. `together`: the words for the whole
 *  group so far, if it was one move, such as a drag: from where it began to where it is now. Its own `title` is only its step. */
export interface Changed {
  is: "change";
  change: Edit;
  tracks?: Id[];
  together?: string;
  answer?: {
    ask: number;
    ids?: Record<MadeUp, Id>;
    outcome?: WhatItDid;
    keep?: Kept;
    stopped?: Stopped;
    recorded?: Recorded[];
  };
}
/** What a Keep did, or would do. `moment`: its press, see `Keeping`. `bars`: fewer than asked for if only that many were
 *  played. `from` and `to`: where they go in the song, in quarter notes. `replaces`: for each track, how many of its clips go or
 *  lose a part. `players`: those that are taken out with a clip that goes, by their names in the song as it was. `notes_stay`:
 *  notes it gave are in what's kept. `left_out`: automation of clips, and settings that were moved, that couldn't be kept. `moved`:
 *  the settings it writes automation for. `still`: those of them that stay where a hand, a ramp or a player left them, so their
 *  automation isn't heard until they're given back. `newer`: so many newer bars were
 *  left out, so that the bars begin where what goes round does: the clip `round`, or without it the bars that loop. `stays`:
 *  with `of`, the first keep can't be taken away, because `who` has changed it, so both are there. */
export interface Kept {
  moment: number;
  bars: number;
  from: number;
  to: number;
  replaces: { track: Id; clips: number }[];
  players?: { id: Id; track: Id; notes_stay?: true }[];
  left_out?: { track?: Id; node: Id; setting: string }[]; // a macro is on no track
  moved?: { node: Id; setting: string }[];
  still?: { node: Id; setting: string }[];
  newer?: number;
  round?: Id;
  stays?: { who?: string; from: number; to: number };
  jumped?: true; // only for a `would_keep` that says a place: without one it would have needed it
}
/** A keep that can still be changed: the change that did it, and how many bars it kept. `newest`: it was asked for as the
 *  newest bars, see `Keeping`. */
export interface ChangeableKeep { number: number; bars: number; newest?: true }
/** What an edit did, beside its facts: the song before all of it against the song after. Only what there is. What's named here
 *  can be gone, and then its name is in the song as it was. */
export interface WhatItDid {
  boxes?: { box: Id; round: Id }[]; // a Notes box that was put round a new node
  silent?: Id[]; // new tracks that nothing comes out of yet
  unheard?: Id[]; // new nodes whose sound goes nowhere
  go_nowhere?: Id[]; // tracks that went to another one, and don't now
  lost_trigger?: Id[]; // nodes that had one
  move_nothing?: Id[]; // controls that moved something
  cleared?: { id: Id; setting?: string }[]; // what a swapped node had, and the new one has no place for
  copied?: { id: Id; copy: Id }[]; // tracks, nodes and clips, not what's in them
  left_out?: Id[]; // what wasn't copied along, or didn't fit on another track: players, cables and curves
  past_end?: { id: Id; notes: number; points: number }[]; // clips whose loop was doubled, and how much past its old end was removed
  no_place?: { node: Id; setting: string }[]; // the same, for curves of a clip that was given in full
  came_back?: { node: Id; setting: string }[]; // asked to go on after a stretch, but what was there before came back
  turned_down?: { id: Id; by: number }[]; // Notes boxes and racks that came to another track, and by how many dB they were turned down there
  automated?: { curve: Id; covers?: Id }[]; // settings that had no curve there. `covers`: the song's own, while the clip plays
  unautomated?: { node: Id; setting: string; in?: Id; follows?: Id }[]; // settings that have none there now, and the curve they follow instead
}
/** What the person's own undo and redo would undo, by number. Neither if there's nothing. While a request is unanswered,
 *  the window waits with both: it may be about to change them. */
export interface Next { undo?: number; redo?: number }

/** A setting that isn't as the song has it: a hand holds it at `now`. `on`: the hand is on it. `back`: what it goes by once
 *  it's given back, a curve or the value in the song. */
export interface Moved { set: Id; field: string; now: Value; by: string; does: "hand"; on: boolean; back: "curve" | "song" }

/** Each of these is sent whole when anything in it changes. `moved` comes after the changes that go with it, so no value is
 *  shown that nobody heard. If nothing in the song changed, it comes before the answer, like the others. */
export interface MovedNow { is: "moved"; moved: Moved[] }
/** A setting that a hand, a ramp or a player has taken from the song, and that `give_back` gives back. `back`: what it then goes
 *  by, a curve or the value in the song. A hand's turn of a setting without a curve is in the song, so it isn't here, unless
 *  someone has set another value since. `on`: the hand is on it. `ends`: when the ramp is there, by the running clock, so one that's past has arrived or was stopped.
 *  `player`: the one that still moves it, also while the song is paused or its loop is late. Without it, a player left it there.
 *  `file`: an exported file sounds different from what's heard now, because it follows the automation, or has the value in the
 *  song. A curve that's only in clips of the grid is in no file, so this can be "song" where `back` is "curve". `comes_back`: its
 *  automation is on, and has it again by itself: when the song comes to `at`, or without that at the next jump or Play. */
export type Taken = { set: Id; field: string; by: string; back: "curve" | "song"; file?: "curve" | "song"; comes_back?: { at?: number } } & ({ does: "hand"; on: boolean } | { does: "ramp"; ends: number } | { does: "player"; player?: Id });
export interface TakenNow { is: "taken"; taken: Taken[] }
/** Knob moves are being recorded, by whom, and what's written now: into the song's automation, or into that of the clip `in`. `from`:
 *  where the knob was taken, in quarter notes, in a clip from its start. `on`: a hand is on it. If not, where it was left is written.
 *  Nothing while it's off. */
export interface Recording { by: string; writing: { set: Id; field: string; in?: Id; from: number; on: boolean }[] }
export interface RecordingNow { is: "recording"; recording: Recording | null }
/** What was recorded into one line, in order. `parts` are in quarter notes, in a clip from its start. `first`: the setting had no
 *  automation there before. */
export interface Recorded { set: Id; field: string; in?: Id; parts: { from: number; until: number }[]; first?: true }
/** What has moved the tempo away from the song's own, for as long as it's moved. What's heard is `tempo` in the place. A ramp
 *  goes to `to`, and is there once `ends` quarter notes have been played in all. It stays after that. `macro`: this one was turned. */
export type TempoTaken = { by: string } & ({ does: "hand"; on: boolean } | { does: "ramp"; to: number; ends: number } | { does: "macro"; node: Id });
export interface TempoTakenNow { is: "tempo_taken"; tempo_taken: TempoTaken | null }
/** One time that automation was turned back on, by "Turn automation back on" or an agent, once it was done. It's no edit, so
 *  What's happened has it from here. `id` is one higher each time. `after`: the newest change by then. `track`: it was for that
 *  one's settings only. `ended`: ramps that were still on their way, and settings' own players, each with whose it was. A player
 *  that goes on with other things isn't in it. `left`: what it left alone, because the hand of `by` was on it. Both name 20 at
 *  most, and `more_ended` and `more_left` count the rest. What's named can be gone from the song by now. */
export interface TurnedOn { id: number; by: string; after: number; track?: Id; ended: { set: Id; field: string; by: string; was: "ramp" | "player" }[]; more_ended?: { ramps: number; players: number }; left: { set: Id; field: string; by: string }[]; more_left?: number }
/** Only the new ones, oldest first. It comes after the changes, and before the answer. `whole` has the newest 50. */
export interface TurnedOnNow { is: "turned_on"; turned_on: TurnedOn[] }
/** A line for History that's no change to the song, so it has no number and no Undo. It's kept with the song, and is there again
 *  after opening it. `id`: a later line has a higher one, some can be left out, and it's another when the song is opened again.
 *  `by`: who did it. `name`: what that agent was called then, for when `people` hasn't got them. `after`: the newest change by
 *  then. `date`: when, as in a change. `saved_rack`: the agent saved a rack to the browser, and this is the rack's name there,
 *  which can be gone or another by now. */
export interface Beside { id: number; by: string; name?: string; after: number; date: number; saved_rack: string }
/** Only the new ones, oldest first. It comes after the changes. `whole` has all that are kept, 200 at most, but none older than
 *  the oldest change in `happened` if that leaves some out. */
export interface BesideNow { is: "beside"; beside: Beside[] }
/** A track whose notes a player gives, on the clip it plays or on the song. One that a player keeps silent is here too. `late`:
 *  what's written plays, because the player's loop isn't ready yet, and it keeps its place. */
export interface Given { track: Id; player: Id; late?: true }
/** It comes after the changes that go with it, so the player is known by then. Empty when no player gives notes. */
export interface GivenNow { is: "given"; given: Given[] }
/** A sample whose recording can't be heard now, so what plays it is silent. One that isn't here is loaded. `cant_be_read`: `why` is
 *  a sentence for a person. `doesnt_fit`: what it needs, and what the other recordings use of what there is for them, in bytes. */
export type NotLoaded = { sample: Id } & ({ how: "loading" | "missing" } | { how: "cant_be_read"; why: string } | { how: "doesnt_fit"; needs: number; used: number; limit: number });
/** It comes after the changes that go with it, so the sample is known by then. While many load it comes ten times a second at most,
 *  and the last always comes. Empty when all are loaded. */
export interface NotLoadedNow { is: "not_loaded"; not_loaded: NotLoaded[] }
/** The nodes that failed while they played and are still switched off because of it, all of them. For one that dawai had added to a
 *  track by itself it's the track. One that's removed can be in it for as long as it would still be heard. `nth`: a number one higher for each
 *  failure while this song is open, so it's another one if it was started again and failed again. */
export interface Failed { node: Id; nth: number }
export interface FailedNow { is: "failed"; failed: Failed[] }
/** How a player is. `waiting`: its start is in what's waiting. `starting`: it has started, and its first loop isn't ready. `by`:
 *  who started it, and nobody when it's `stopped`. A `state` that isn't known here counts as stopped. `late`: it was asked for
 *  in time and wasn't ready, so what's written plays for now. `why`: dawai's words for how it stopped, and `failed` if its code
 *  is at fault. `name` and `track`: only for one that's gone from the song and still heard, while its removal waits. `left_out`:
 *  it's heard, and a file only has what it gave where that was kept. That goes for every file, or only for one with anything of
 *  this stretch in it, in quarter notes: where its clip is. */
export interface PlayerNow { player: Id; state: "waiting" | "starting" | "running" | "stopped"; by?: string; late?: true; why?: string; failed?: true; name?: string; track?: string; left_out?: true | { from: number; to: number }; not_heard?: NotHeard[]; not_moving?: NotMoving[]; took_back?: string }
/** A track or a setting that a running player gives something for and isn't heard on, because `instead`, another player, is. */
export type NotHeard = ({ track: Id } | { set: Id; field: string }) & { instead: Id };
/** A setting that a running player leaves alone, because `by` gave it back, which starting the player again ends, or gives a
 *  value for that isn't taken, because `by`'s hand or ramp has it (`held`). `took_back`, on a player: it moved one setting only,
 *  and stopped when this one gave that back. */
export interface NotMoving { set: Id; field: string; by: string; held?: true }
/** Every player that's being heard: one whose adding still waits isn't in it yet, and one whose removal waits still is. It
 *  comes after the changes that go with it. */
export interface PlayersNow { is: "players"; players: PlayerNow[] }
/** Sent when it differs from what was sent last, after the changes that go with it. */
export interface KeepsNow { is: "keeps"; keeps: ChangeableKeep[] }
/** A file or a folder of stems that's asked for, by anyone. `export` is its number, never used again while dawai runs.
 *  `name`: what the file or folder is called: the one it's promised, and once it's done the one it got. `by`: who asked. If
 *  that's not the person here, `by_name` is what they're called: they may have asked in another song, whose people aren't in
 *  `people`. `bars`: when only some were asked for. Such a file loops: it's cut at the last bar line, without a tail. `folder`: what the folder is called that was picked for it, also if it fails, never where it is. Without it, it's `Exports`. `going`: `done` is how far it is, from 0 to 1. `done`: how long the sound is, and how many samples were over 0 dB and
 *  were cut there (`over`, in all files together). `silent`: the bars that are, never said for stems. `files`: how many a folder
 *  got. `broke`: the names of what broke
 *  on the way, which is missing from there on. `off` and `moved`: the settings that sounded different from the file when it was
 *  asked for, as a person calls them, because the song can be gone since. The file follows the automation of those in `off`,
 *  and has the song's own value for those in `moved`. `players`: the names of those that ran then and that it leaves out, but for
 *  what was kept. For stems, none of Master's. `failed`: `why` is for a person, without a capital or a full stop, and nothing of
 *  it is left. */
export type Exporting = { export: number; name: string; by: string; by_name?: string; bars?: Bars; folder?: string; off?: string[]; moved?: string[]; players?: string[] } & (
  | { how: "waiting" }
  | { how: "going"; done: number }
  | { how: "done"; seconds: number; over: number; silent?: Bars[]; files?: number; broke?: string[] }
  | { how: "failed"; why: string }
  | { how: "cancelled" });
/** The box on Master that makes it louder, such as its limiter, and by which setting, such as `set.push`. null: there's none. */
export interface Louder { set: Id; field: string }
export interface LouderNow { is: "louder"; louder: Louder | null }
/** Those that aren't done, and the newest that have ended, oldest first. They go on when another song is opened. It's sent
 *  when anything in it differs from what was sent last, `done` in whole hundredths. */
export interface ExportsNow { is: "exports"; exports: Exporting[] }
export interface WhatMeasured { measuring: number; bars: Bars; after: number; not_landed?: number[]; missing?: string[] }
/** What's being measured, or was last. There's only one, and none once another song is open. `measuring` is its number, never used
 *  again while dawai runs. `bars`: which they are, also for the whole song. `after`: the song's newest change when it was asked for,
 *  which is in it, and 0 if there was none. So the song has changed since if there's a later one. `not_landed`: changes that are in
 *  it, though they weren't heard yet then. `missing`: the names of recordings that weren't loaded, so they're silent in it. `failed`:
 *  `why` is for a person, without a capital or a full stop. `broke`: the node that went wrong, if that's why, as it was called,
 *  and its track. */
export type Measuring = WhatMeasured & { what: "song" | "4 bars" } & (
  | { how: "waiting" }
  | { how: "going"; done: number }
  | { how: "done"; found: Measured }
  | { how: "failed"; why: string; broke?: { id: Id; name: string; track?: Id } }
  | { how: "cancelled" });
/** The same, for the push that makes the song as loud as `aim`, in LUFS. It takes a few tries of the whole song: `try` counts them
 *  from 1, and `done` is how far that one is. `found`: nothing is set yet. `push` is in dB, and `loudness` is what the song measured
 *  with it. If that's not near enough it isn't `reached`, and it's the nearest there was. `end`: the push is as far as it goes. */
export type FindingPush = WhatMeasured & { what: "push"; aim: number } & (
  | { how: "waiting" }
  | { how: "going"; try: number; done: number }
  | { how: "found"; found: FoundPush }
  | { how: "failed"; why: string; broke?: { id: Id; name: string; track?: Id } }
  | { how: "cancelled" });
export interface FoundPush { push: number; loudness: number; reached: boolean; end?: "up" | "down" }
/** The numbers are `hear`'s, not rounded. `loudness` is in LUFS and `peak` in dB, and for silence they're null. Something very quiet
 *  can have a peak and no loudness. `over`: how many samples would clip. `balance`: the share in 20–60, 60–250, 250–500, 500–2,000,
 *  2,000–6,000 and over 6,000 Hz, in dB: 0 is all of the sound, and null is none. `tracks`: in the song's order, without Master.
 *  `silent`: why nothing is heard of it. `on_kick`: how many of its `notes` begin with a kick's, left out if there's no kick, or
 *  all it plays is the kick. `clashes`: the worst three at most, the worst first, left out if fewer than two tracks could be
 *  compared. `at` is in quarter notes of the song. `goes_nowhere`: it reaches neither Master nor another track, so it isn't in the
 *  mix, though it may well play. */
export interface Measured { loudness: number | null; peak: number | null; over: number; balance: (number | null)[]; tracks: MeasuredTrack[]; clashes?: Clash[] }
export interface MeasuredTrack { id: Id; notes: number; on_kick?: number; goes_nowhere?: true; silent?: SilentTrack }
/** `after_the_end`: the song has an end that's set, and it's before what the track has there. `no_notes`: its clips have none there. `outside_boxes`: none of its Notes boxes plays any of its notes. `no_recording`: it has none
 *  for any of its notes. `not_loaded`: it has, and none of those can be heard now. `NotLoaded` says why. */
export type SilentTrack = "muted" | "level_off" | "no_notes_box" | "no_clip" | "after_the_end" | "no_notes" | "outside_boxes" | "no_recording" | "not_loaded" | "unclear";
export interface Clash { tracks: [Id, Id]; hz: { from: number; to: number }; at: { from: number; to: number }[] }
/** Sent when it differs from what was sent last, `done` in whole hundredths. */
export interface MeasuringNow { is: "measuring"; measuring: Measuring | FindingPush | null }
/** The racks that are saved for every song. `reading`: dawai hasn't read them yet, so nobody knows whether there are any. `cant`:
 *  it couldn't. `wrong` and `fix` are for a person. `read`: all there are, in the order they were saved. */
export type Racks = { how: "reading" } | { how: "cant"; wrong: string; fix: string } | { how: "read"; racks: SavedRack[] };
/** `saved`: its number, which it keeps for good, whatever it's called. `by`: what the agent was called that saved it. A person's
 *  has none. `sort`: `instrument` if something in it makes sound, `control` if it has only controls, and else `effect`. `holds`: the
 *  names of what's in it, in the order of the sound, controls last. `newer`: a newer dawai saved it. `unreadable`: it's damaged, and its
 *  `name` can be empty. Those two can only be removed. */
export type SavedRack = { saved: number; name: string; by?: string } & (
  | { sort: "instrument" | "effect" | "control"; holds: string[]; wrong?: never }
  | { wrong: "newer" | "unreadable"; sort?: never; holds?: never });
/** Sent whole whenever it's different, whoever changed it. */
export interface RacksNow { is: "racks"; racks: Racks }
/** What a rack is saved without. `name` is of the thing outside it, whichever way the cable went. `sidechain`: a sound that
 *  triggered or moved something in it. `control`: one of the two moved the other. */
export type StaysBehind = "sidechain" | "control";
export interface SavedWithout { is: StaysBehind; name: string }
/** A version of the song: it as it was when it was made. `name`: what it's been given, and without one it's called by its
 *  number. `date`: when it was made, as in a change. `by`: who made it, by name, and "You" for the person at this Mac.
 *  `cant`: this dawai can't read it, and then `date` can be 0 and `by` empty, which aren't shown. `by` is empty too for another
 *  person whose name isn't known. */
export interface Version { version: number; name?: string; date: number; by: string; cant?: "damaged" | "newer" }
/** All of the song's versions, newest first. It comes after the whole song and whenever it's different. `on`: the one that's
 *  open now, and whether the song has changed since. It's left out when there's none. */
export interface VersionsNow { is: "versions"; versions: Version[]; on?: { version: number; changed: boolean } }
/** What the folder is called that the open song is in, never where that is. None if it's kept nowhere. It's in `whole`, and comes by
 *  itself whenever it's different. */
export interface SongInNow { is: "song_in"; song_in: string | null }
/** The open song's number, as in `hello`. It's in `whole`, and comes by itself when it's another one, after a "Save as". */
export interface SongNumberNow { is: "song_number"; song_number: number | null }
/** Everybody has gone on in another song, which has all that the one before had. It comes once, as it happens, to every window, and
 *  isn't in `whole`: after the new name and `song_number`, and before the answer to the window that asked, which needs no notice. `by`: who did it, as in a
 *  change. `name`: of the new song. `before`: the one that stayed as it was, for `open_song`. `left_out`: as in the answer to
 *  `save_as`. */
export interface SavedAs { is: "saved_as"; by: string; name: string; before: { song: number; name: string }; left_out?: string[] }
/** The song has become one of its versions. It comes once, as it happens, as `saved_as` does: after the change, and before the answer to the
 *  window that asked. Of two in one go only the newest comes. `change`: the one to undo, which can still wait for its bar. `name`: what the version was
 *  called then, if it had a name. `made_version`: the version that the work until then became, if it was in none. */
export interface VersionOpened { is: "version_opened"; change: number; by: string; version: number; name?: string; made_version?: number }
/** How far the recordings of a `save_as` are copied, from 0 to 1. Only while they're being copied. */
export interface SavingAsNow { is: "saving_as"; done: number }
/** The name others see for the person at this Mac, in songs they're sent. In `people` they're "You". Agents never get it. */
export interface YourNameNow { is: "your_name"; your_name: string }
export interface PeopleNow { is: "people"; people: Someone[] }
export interface WaitingNow { is: "waiting"; waiting: Waiting[] }
/** It comes with the `playback` and the `waiting` of the same moment, before the answer to whoever asked. */
export interface PlaysNow { is: "plays"; plays: Plays[] }
export interface LoopNow { is: "loop"; loop: Looping }
/** Before the `playback` of the same moment, and before the answer to whoever moved it. */
export interface PlayMarkerNow { is: "play_marker"; play_marker: PlayMarker }
/** The tracks that are soloed, each with who did it, and the ones nothing is heard of because of it. Both are empty when
 *  nothing is soloed. A soloed track that's removed doesn't count, and isn't in here, until it's back. */
export interface Solo { tracks: { track: Id; by: string }[]; unheard: Id[] }
export interface SoloNow { is: "solo"; solo: Solo }
export interface BarsNow { is: "bars"; bars: NextBar[] }
export interface PlaybackNow { is: "playback"; playback: Playback }
export interface SavingNow { is: "saving"; saving: Saving }
/** All there are now, in no order. */
export interface TroublesNow { is: "troubles"; troubles: Trouble[] }
/** Null once the Mac keeps up again. */
export interface BusyNow { is: "busy"; busy: Busy | null }
export interface VolumeNow { is: "volume"; volume: Volume }
export interface NextNow { is: "next"; next: Next }

/** A request that was done. By itself, it changed nothing in the song. In `whole` it can also be one that did: `number` is
 *  the change it made, and `ids` and `outcome` are as in `change`. If an edit changed nothing, `ids` can still have a name for
 *  something that was there already. `address` is where agents connect, whole, and `key` is the
 *  part of it that nobody should see: it's only there to be copied, and never in a log or a message about what's wrong.
 *  `new_key`: the old one was damaged, so agents that knew it have to be told this address. `made`: the person last made a new one
 *  then, in milliseconds since 1970, and the same goes for those.
 *  `instructions`: what an agent should read before it works here, to copy. `songs`: by name, and one is `open`.
 *  `stopped`: what `stop_agents` ended. `recorded`: what was recorded, once that goes off. `export`: the number of the one that `export` began, and `measuring` of what `measure` began. `found`: what a search gave, the best first, and `more` how many others there are that were left out. `keep`: what `would_keep` or `keep` found
 *  or did. `older`: what `older` asked for. `sample`: what `make_sample` made, with its `notes`, sentences without a full stop.
 *  `saved`, `name`, `beside` and `without`: what came of `save_rack`. */
export interface Answer {
  is: "answer";
  ask: number;
  notes?: string[];
  number?: number;
  ids?: Record<MadeUp, Id>;
  outcome?: WhatItDid;
  address?: string;
  key?: string;
  new_key?: true;
  made?: number;
  instructions?: string;
  export?: number;
  measuring?: number;
  sample?: Id;
  saved?: number;
  name?: string;
  beside?: number;
  without?: SavedWithout[];
  songs?: SongName[];
  recent_songs?: RecentSongs;
  free_name?: { name: string; in: string }; // `in`: what the folder is called that it's free in
  found?: Found[];
  more?: number;
  older?: Older;
  keep?: Kept;
  stopped?: Stopped;
  recorded?: Recorded[];
  silent?: Silent;
  /** What came of `new_version` (`version`, `same`) and `open_version` (`change`, `made_version`). */
  version?: number;
  same?: true;
  change?: number;
  made_version?: number;
  /** What came of `save_as`. */
  left_out?: string[];
}
/** Why nobody hears a note that was tried: nothing on its track plays notes, the track or Master is muted, another track is soloed, or none of
 *  the recordings it plays is there yet, or it wasn't read from its folder in time. */
export type Silent = "no instrument" | "muted" | "not soloed" | "not loaded";
/** The shape of a sound that this window tried with `try_sound`. `note` is that press's own number, `seconds` how much of the sound it
 *  covers, from its beginning, and `parts` 120 numbers from 0 to 1, left to right, for how loud each part is. The loudest is always 1,
 *  however quiet the sound. A recording is shown as it plays once, 30 seconds of it at most, and one of dawai's own for the first
 *  4 seconds with its key held, or for as long as it's heard if that's less.
 *
 *  It's no answer. It comes by itself after the answer to that press, usually well within a second, and also if the key is up by then. Once
 *  another key is pressed for a sound, the one before isn't told any more. One that was on its way can still come: its `note` says so.
 *  There's none for a press with a `pitch`, one that was refused or is "not loaded", or a sound that's silent, and one that's lost with
 *  its connection or by a pause doesn't come again before the next press. */
export interface WaveformNow { is: "waveform"; note: number; seconds: number; parts: number[] }
/** What `stop_agents` ended: how many changes it cancelled, ramps (one on the tempo too) and players. The song
 *  plays on. `stays`: the changes that still wait, because a person's needs them, or a later edit that isn't cancelled does. */
export interface Stopped { cancelled: number; ramps: number; players: number; stays: number[] }
export interface SongName { name: string; open?: true }
/** `in`: what the folder is called that it's in. `save_in`: the folder used last, left out if this dawai has none for songs. */
export interface RecentSongs { songs: { song: number; name: string; in: string }[]; save_in?: { save_in: number; name: string } }
export type Why = "only_online" | "newer" | "damaged" | "failed" | "not_allowed" | "not_there" | "open" | "in_the_way" | "loop" | "in_use" | "changed_since" | "gone_since" | "added_to_since" | "already_undone";
/** A request that changed nothing. `wrong` and `fix` are one sentence each, for a person. A new thing goes by its made-up name.
 *  `step`: which of an edit's steps it's about, counted from 0, if that's known. For
 *  `would_keep` and `keep`: `field` is "bars" or "at" if it's about one of them, `needs_place`: it has to be said where the bars
 *  go, and `moment`: the press, in every refusal of one that came without `of`. For an `undo` of the person's own change:
 *  `before`, the number their undo would have if that change weren't there, so that the next one can try it. For `rename_rack`:
 *  `beside`, the one that has the name. For `inside`: `versions`, if those can be read. */
export interface Refused { is: "refused"; ask: number; wrong: string; fix?: string; step?: number; why?: Why; id?: Ref; name?: string; field?: string; causes?: Cause[]; causes_in_all?: number; needs_place?: true; moment?: number; before?: number; beside?: number; versions?: Version[] }
export interface Cause { id?: Ref; name?: string; field?: string; number?: number; who?: string }

/** The song has stopped for good because of a fault in dawai. The sound may go on. It answers all that was still open: nobody
 *  knows any more what became of it. A window that connects later hears this after `hello`, instead of `nodes` and `whole`.
 *  `wrong` and `fix` are as in `refused`. Only `pause` is still done, and it ends all sound for good, what rings too: then every
 *  window hears this again, with `quiet`. */
export interface Fault { is: "fault"; wrong: string; fix: string; quiet?: true }
/** dawai is about to stop, on purpose. */
export interface Stopping { is: "stopping" }

export type FromDawai =
  | Hello
  | No
  | NodeList
  | Whole
  | Changed
  | PeopleNow
  | WaitingNow
  | PlaysNow
  | LoopNow
  | PlayMarkerNow
  | SoloNow
  | BarsNow
  | BusyNow
  | PlaybackNow
  | SavingNow
  | TroublesNow
  | VolumeNow
  | WaveformNow
  | NextNow
  | MovedNow
  | TakenNow
  | RecordingNow
  | TempoTakenNow
  | TurnedOnNow
  | BesideNow
  | GivenNow
  | NotLoadedNow
  | FailedNow
  | PlayersNow
  | KeepsNow
  | ExportsNow
  | LouderNow
  | RacksNow
  | YourNameNow
  | VersionsNow
  | SavingAsNow
  | SongInNow
  | SongNumberNow
  | SavedAs
  | VersionOpened
  | MeasuringNow
  | Answer
  | Refused
  | Fault
  | Stopping
  ;
export type FromWindow =
  | WindowHello
  | Ask
  | Chose
  | Here
  | Watches
  ;

// The second connection. The window says `hello` there too, with the `window` it was given, and dawai says nothing back.

export interface HelloAgain { is: "hello"; version: number; secret: string; window: string }
/** Where the song is heard now, about 30 times a second while it plays. The place counts only if its `turn` is the one in
 *  the last `playback`. The levels always count: how far from 0 each track's sound has been since the one before, left and
 *  right, where 1 is the most a sound device can play. A track that isn't there is silent.
 *  `readings`: what the nodes in `watches` show, by the id in their `shows`, in the number's own unit. There are three cases:
 *  - Without the field, nothing new has been played since the message before: leave what's drawn as it is.
 *  - The field without a node: that node is at rest. A compressor and a limiter then turn nothing down, and a gate is shut.
 *  - The field with it: the least and the most since the message before.
 *  While the song stands still every message has the field, so nothing is left standing if one is lost. A node that has just come
 *  into `watches` is at rest until a message has it, and while nothing plays one message comes to say so. Else readings never make a
 *  message come by themselves. All windows get what any of them watches.
 *  `swings`: where cables have the settings of the nodes in `watches` now, by the setting's id, in its own unit and with what it's set
 *  to in it: the least and the most since the message before, over the voices that sound. In a Notes box without a note it's where a
 *  new one would begin. It's only for drawing: a hand drags from `moving` or the song's value as always, or what the cables add
 *  would count twice. It's there whenever `readings` is, for a dawai that has `swings` in `takes`:
 *  - Without the field: leave what's drawn as it is.
 *  - The field without a setting: draw it where it's set. No cable moves it any more, its node is off, or it isn't known yet where an
 *    LFO or an envelope has it, as before the first Play.
 *  - While the song stands still too, one message comes each time that one of them is elsewhere, as when a macro is turned, and it
 *    has all of them. What an LFO or an envelope moves stays where it last was then, but a Free LFO
 *    goes on, for as long as the sound device is open.
 *  `clipped`: how many times Master has been over 0 dB since dawai opened this song. It only goes up, so if a message is lost
 *  the next one still says it, and it starts again at 0 only with a new `run`. Count it whatever the `turn`.
 *  `loud`: how loud the mix has been over the last 3 seconds, in LUFS, after everything on Master and whatever Volume is at.
 *  Without it that isn't known, so show "–": the song stands still, hasn't played for 3 seconds yet or was silent for that long,
 *  dawai has missed some of the sound, or there's no sound device. `moving`:
 *  each number that sounds at another value than the song has stored, and where it is, in its own unit: a ramp, a player or a
 *  curve has it there, or the edit that sets it still waits. One that's just at the stored value isn't there, such as a ramp's in its first moment. Those a hand has are in
 *  `moved` instead. `movers`: what has each of those numbers there. One in `moving` that isn't in `movers` isn't known, and
 *  then nothing may say what moves it. After a pause it only comes while something is heard, once each time that falls
 *  silent, when something in `moving`, `movers` or `waits` is different from what the window knows, and when `clipped` is.
 *  `waits`: what isn't a number and a change still waits to set, by the field's own name in the song: `set.mute` and any other
 *  switch or choice of a node, `on` for whether it's on, and a cable's `tap`. Two numbers too, in quarter notes a minute: a tempo's `bpm`,
 *  also while something else has the tempo, and a node's `tempo`, for how far a macro moves it. And under `song` its `end`, a place in quarter notes: `null` on either side is that none is set. The song has the new value already. A setting that a hand, a
 *  ramp or a player has, or that has a curve anywhere, isn't there. Whoever sets it to the value the song has already makes a change
 *  all the same: that's heard at once, and undoing it lets the other one wait again. */
export interface PlaceNow { is: "place"; turn: number; place: Playing; levels: Record<string, [number, number]>; readings?: Record<string, Record<string, [number, number]>>; swings?: Record<string, Record<string, [number, number]>>; clipped: number; loud?: number; moving: Record<string, Record<string, number>>; movers: Record<string, Record<string, Mover>>; waits?: Record<string, Record<string, WaitsFor>> }
/** `is`: what's heard. `next`: the first change that sets it to something else, by its number in `waiting`, and to what. */
export interface WaitsFor { is: boolean | string | number | null; next: { change: number; to: boolean | string | number | null } }
/** `curve`: automation, in the clip that plays or in the arrangement. `ramp`: `by` is whose it is, and is only there if that
 *  one is in `people`. While it's `on` its way, `to` is where it goes, in the setting's own unit, and `ends` when it's there,
 *  by the running clock, as in `lands.running`. Once it has arrived or was stopped it stays where it is, without those two.
 *  `player`: which one moves it, and `by` is who started that. `waits`: nothing moves it. It's still where it was, until a
 *  change that sets it lands. `next`, with any of them: that change, by its number in `waiting`, and what it sets, in the setting's
 *  own unit. Of several it's the one that lands first. That's told with the change, or at once after it. */
export interface WillBe { change: number; to?: number } // without `to` it only makes the node another type
export type Mover = { next?: WillBe } & ({ does: "curve" } | { does: "waits" } | { does: "ramp"; by?: string; on: true; to: number; ends: number } | { does: "ramp"; by?: string; on: false } | { does: "player"; player: Id; by?: string });
export type Droppable = PlaceNow;

// A connection for a sound file or a saved rack, one for each, and one at a time for each window. dawai only gets what's in the file and its
// name, never where it is. After `ready` the window sends the first piece, as a binary message of at most `PIECE` bytes, and
// another after each `took`. Once all have come, dawai reads the file, which takes a moment, and says `read`. Then one edit can
// use it, with `add_sample`. The window closes this connection when that's answered: what no edit used goes with it, and so does
// everything if it closes before. If dawai closes it without a `no`, another song has been opened, or dawai has stopped.

export interface HelloFile { is: "hello"; version: number; secret: string; window: string; file: { name: string; bytes: number } }
export const PIECE = 1 << 20;
/** The same for a sound in a folder that a person picked, by the number its row has. The window sends no pieces: dawai reads the
 *  file itself, says `ready` once it's open, and `took` now and then. All else is as with a file. */
export interface HelloSound { is: "hello"; version: number; secret: string; window: string; sound: number }
/** The same for a saved rack, by its number in `racks`, with or without recordings. `instead`: the track whose sound it will take the
 *  place of, for an instrument only. dawai then plays both, out of hearing, so that it comes in no louder. It copies the recordings
 *  into the song and says `read`, without `ready` or `took` before that. Then one edit can use it, with `add_sound`, `saved` and the same
 *  track. Closing the connection before that cancels it, and nothing of it stays. Only for a dawai that has `racks` in `takes`. */
export interface HelloRack { is: "hello"; version: number; secret: string; window: string; saved: number; instead?: Id }
export interface RackRead { is: "read"; saved: number; name: string }
/** `bytes`: how long it is, for a sound from a folder only. */
export interface Ready { is: "ready"; bytes?: number }
/** How many bytes dawai has in all. */
export interface Took { is: "took"; bytes: number }
/** `file`: what the sample has in `file`. `name`: what it would be called. `same`: the sample that has that file already. */
export interface Read { is: "read"; file: string; name: string; same?: Id }
/** Why a file can't come in. `not_sound`: it's no sound file. `unsupported`: a kind that dawai can't read, or far more in it
 *  than sound. `memory`, `disk`: no room there, or it couldn't be written. `stopped`: nothing came for a minute. `busy`: the
 *  window's last one is still there. `no_folder`: this song isn't kept in a folder. The others are only about a sound from a
 *  folder or a saved rack. `gone`: it isn't there now, or not listed any more. `not_answering`: its disk isn't. `failed`: it can't be read for
 *  another reason, or it changed meanwhile. For a rack from a newer dawai it's `unsupported`, and for a damaged one `damaged`. */
export type CantBring = "not_sound" | "unsupported" | "damaged" | "memory" | "disk" | "stopped" | "busy" | "no_folder" | "gone" | "not_allowed" | "only_online" | "not_answering" | "failed";
/** Instead of `ready`, `took` or `read`, and then the connection closes. `wrong` and `fix` are as in `refused`. */
export interface NoFile extends No { why: CantBring }
/** With the wrong secret, or from another version, it's a `No` without `why`. */
export type AboutFile =
  | Ready
  | Took
  | Read
  | NoFile
  | No
  ;
export type AboutRack = RackRead | NoFile | No;

// A connection for a folder that a person picked in the Mac's own dialog. Only the Mac app has it, never the page: the secret is
// `app_secret` in running.json, which no page is given, and dawai doesn't take it from one. The app says hello with the folder,
// dawai answers once, and the connection closes. A song is picked the same way: on the disk it's a folder too. So it can do nothing else, and a window's or an agent's can't do this. The page
// asks the app with `POST /pick`, and gets the number and the name or why not, never where the folder is: see shell/program.ts.

/** `for`: to look through, for exports, to keep songs in (`save_in`), or a `song` to open. `path`: where it is on this Mac. */
export interface HelloApp { is: "hello"; version: number; secret: string; picked: { for: PickFor; path: string } }
export type PickFor = "browse" | "exports" | "save_in" | "song";
/** `folder`: its number, good only for what it was picked for. One for exports or for songs is good until dawai stops.
 *  `song`: a song's number, for `open_song`. `name`: what it's called. */
export type Picked = { is: "picked"; name: string } & ({ folder: number; song?: never } | { song: number; folder?: never });
/** Why a folder isn't taken. `not_there`: gone, or no folder. `whole_disk`, `home`, `library`: macOS would ask about one place after
 *  another. iCloud Drive is fine, and to look through also other clouds and the Mac's own loops. `another_app`: nothing of ours may be written there. It's for all but `browse`. `not_a_song`: only for `song`. `is_a_song`: only for `save_in`, a folder that is a song or in one. `dawais_own`: only for `save_in`, where dawai keeps its own files. */
export type CantPick = "dawais_own" | "is_a_song" | "not_a_song" | "not_there" | "whole_disk" | "home" | "library" | "another_app";
/** Instead of `picked`. `wrong` and `fix` are for a person, and don't say where the folder is. */
export interface NotPicked extends No { why: CantPick }
/** With the wrong secret, or from another version, it's a `No` without `why`. */
export type AboutFolder =
  | Picked
  | NotPicked
  | No
  ;

// A connection for the folders of sounds that a person picked to look through. Each window has one of its own, with the window's
// `secret`, for as long as it wants. It goes on when another song is opened, and nothing on it stands in front of the song. No
// message here says where a folder is. Only for a dawai that has `folders` in `takes`.
//
// dawai answers with `folders`, and says it again whenever it's different, at most ten times a second. What's asked for is
// answered in order with an `answer`, a `refused`, `sounds` or `rows`. Nothing is read before a person opens a folder or looks again.
//
// A window that shows songs in these folders says `songs` in its hello, if dawai has `songs_in_folders` in `takes`. Only then is
// there anything about songs in `folders` and `rows`, and then the songs folder is in the list as well. Without it all of it is as
// it was before there were any. A song goes by its `song`, the same number as in `hello`, `recent_songs` and `open_song`, whatever
// folder it's listed in. So the open one is the one with the number from `hello`. Only its name was looked at: nothing in a song is
// read before somebody asks what's `inside` it.

export interface HelloFolders { is: "hello"; version: number; secret: string; folders: true; songs?: true }
/** What can be asked for here. `ask` is as on the first connection, with numbers of its own. */
export interface AsksOfFolders {
  /** A person opens this folder, or presses "Read them": it's read, unless it's being read already. What was found the time before
   *  stays until that's done. One the Mac doesn't let dawai read isn't tried again. It's answered at once, and `folders` says how
   *  it goes. */
  open_folder: { folder: number };
  /** "Look again". The same, and one the Mac doesn't let dawai read is tried again too. */
  look_again: { folder: number };
  /** Takes the folder out of the list. Nothing in it is touched. The songs folder is always in it, so that's refused. Its
   *  number is as good as any in `new_song` and `free_name`. */
  remove_folder: { folder: number };
  /** The sounds of one folder, or of all, in the order they're shown: folder by folder, each with its own sounds by name first and
   *  then the folders in it. `for` is a search, 80 characters at most: each word of it is in the sound's name or in that of the
   *  folder it lies in. The answer has 200 at most. For the next ones, `from` is how many there are already. While a folder is
   *  being read for the first time, more only come at its end. */
  sounds: { folder?: number; for?: string; from?: number };
  /** What's right in one folder, as it's shown: the folders in it first, by name, and then its own sounds. `folder` is the picked
   *  one, and `in` one inside it, by its `inner`. Without `in` it's the picked one itself. The answer has 200 at most, and `from`
   *  counts folders and sounds alike. While it's being read for the first time there's more each time, and `folders` says when.
   *  A folder that isn't there now is `refused` with `why: "not_there"`. Only for a dawai that has `folder_rows` in `takes`.
   *  With `songs` in the hello its songs come before the folders, by name, and count as the others do. */
  rows: { folder: number; in?: number; from?: number };
  /** The songs in all the folders that have been read, in the order they're shown. `for` is as in `sounds`: each word of it is in the song's
   *  name or in that of the folder it's in. Without it it's all of them. The answer is `songs_found`. Only for a dawai that
   *  has `songs_in_folders` in `takes`. */
  find_songs: { for?: string };
  /** Gives a song that's closed another name, and its folder too, which is the same. Not the open one: that's an `edit` of its
   *  `name`. It takes as long as its disk does, and what's asked after it is answered meanwhile. The answer has nothing in it, and comes once it's done. If it's
   *  refused, nothing has changed. `field` is "name" if it's about the name, such as one that's taken in that folder, and there's
   *  no `why` then. Otherwise `why` is `open` (it's the open one by now), `in_use` (another dawai has it open), `not_there`,
   *  `only_online`, `not_allowed` or `failed`. One at a time for all windows, and a second one waits for its turn. Only for a dawai that has `songs_in_folders` in `takes`. */
  rename_song: { song: number; name: string };
  /** Puts a song that's closed into the Mac's Bin, whole. It's put back from there in Finder. Not the open one, nor one that
   *  another dawai has open. The answer has nothing in it, and comes once it's there; `folders` then says what's left.
   *  If it's `refused`, nothing was moved, and it has `why` as `rename_song` has it. Only for a dawai that has `bin_songs` in `takes`, as the next. */
  bin_song: { song: number };
  /** "Show in Finder": the song's folder, selected in a Finder window on the Mac that dawai runs on. The open one too. */
  show_song: { song: number };
  /** What's in a song: its sounds and its versions, or only the sounds of one `version`. The song isn't opened, and nothing in it is
   *  changed. It takes as long as its disk does, and what's asked after it is answered meanwhile. The answer is `inside`, with 200
   *  sounds at most, and `from` is how many there are already. For the open one it's what was last written of it, which can be a
   *  minute old, so show its sounds from `whole`.
   *
   *  If its sounds can't be read it's `refused`, with `why`: `not_there`, `only_online`, `newer`, `damaged`, `not_allowed` or `failed`,
   *  and `versions` if those can be read. Only for a dawai that has `inside_songs` in `takes`. */
  inside: { song: number; version?: number; from?: number };
}
export type AskOfFolders = { [A in keyof AsksOfFolders]: { is: A; ask: number } & AsksOfFolders[A] }[keyof AsksOfFolders];
/** The sounds whose rows are on the screen now, 200 at most, in place of the last ones. dawai looks up how long those are, and
 *  says so with `lengths`. It has no `ask`, as nothing is answered. */
export interface OnScreen { is: "on_screen"; sounds: number[] }

/** All that were picked, in that order. `wrong` and `fix`: what's wrong with the list itself, for a person. The rest is only for a
 *  window that said `songs`. The songs folder is then the first, without anybody having picked it. `named` goes up whenever a song in
 *  them may have got another name: ask again for the `rows` and the search on the screen. */
export interface FoldersNow { is: "folders"; folders: PickedFolder[]; named?: number; wrong?: string; fix?: string }
/** `folder`: its number, which stays the same when dawai starts again. `sounds`: how many it had when it was last read, and it's
 *  there as long as those can be shown. `links`: how many were left out. `only_the_first`: there are more sounds than these.
 *  `left_out`: how many folders in it weren't looked through, because they can't be read or are too deep in it.
 *  `songs`: how many it had then, beside `sounds`. `own`: it's the songs folder, which can't be taken out. If it isn't on the disk
 *  yet, it's empty.
 *
 *  `not_read`: not since dawai started. `waiting`: others are read first. `others_hang`: and those are on disks that aren't
 *  answering. `quiet`: for 2 seconds nothing has come, so the Mac may be asking the person something. `not_answering`: for 10
 *  seconds, and it goes on by itself if the disk comes back. */
export type PickedFolder = { folder: number; name: string; sounds?: number; songs?: number; own?: true; links?: number; only_the_first?: true; left_out?: number } & (
  | { how: "not_read" | "waiting" | "others_hang" | "not_answering" | "read" }
  | { how: "reading" | "quiet"; so_far: number }
  | { how: "cant"; why: CantRead });
/** `gone`: it isn't there now. `not_answering`: the disk gave up. `whole_disk`, `home`, `library`: something else is there now,
 *  which can't be picked. */
export type CantRead = "gone" | "not_allowed" | "only_online" | "not_answering" | "failed" | CantPick;
/** `all`: how many there are. `not_read`: how many of the folders that were asked for weren't read since dawai started. */
export interface SoundsFound { is: "sounds"; ask: number; sounds: SoundInFolder[]; all: number; not_read: number }
/** The answer to `rows`. `all`: how many songs, folders and sounds are right in that folder. */
export interface RowsFound { is: "rows"; ask: number; rows: RowInFolder[]; all: number }
export type RowInFolder = SongInFolder | InnerFolder | SoundInFolder;
/** `song`: its number. `name`: what its folder is called. The open one can have another name until it's closed, so show the one that
 *  it has in `whole`. `folder` and `in` are as in `SoundInFolder`. A folder that's picked and is in another one that's picked has
 *  its songs in both, each with the same number. */
export interface SongInFolder { song: number; name: string; folder: number; in?: { id: number; name: string } }
/** The answer to `find_songs`, 200 at most, and each song once. `all`: how many there are. `not_read`: how many of the folders weren't
 *  read since dawai started, with the songs folder. That one isn't counted in the `not_read` of `sounds`. */
export interface SongsFound { is: "songs_found"; ask: number; songs: SongInFolder[]; all: number; not_read: number }
/** The answer to `inside`. `all`: how many sounds there are. `versions`: newest first, and none if one version was asked for. */
export interface InsideSong { is: "inside"; ask: number; sounds: SoundInSong[]; all: number; versions: Version[] }
/** A recording in a song, by the name it has there. `sound`: its number, as good as one in a folder, so it's heard with `try_sound`
 *  (`in_folder`) and brought in with a `HelloSound` the same way. It's the same whenever that song is asked, in each of its
 *  versions too. `length`: in seconds. `missing`: its file isn't there, or isn't the one it was, so it can't be used. The second is
 *  only found out by reading it, so it can also turn out once somebody wants to hear it: that's refused, and it's `missing` from then on. */
export interface SoundInSong { sound: number; name: string; length: number; missing?: true }
/** A folder in a picked one. `inner`: its number, good as long as a sound's, and the same as `in.id` of the sounds in it. `sounds`:
 *  how many there are in it and in all the folders below it. `songs`: the same of songs, for a window that said `songs`. One without any of
 *  either isn't listed. */
export interface InnerFolder { inner: number; name: string; sounds: number; songs?: number }
/** `sound`: its number, good until dawai stops, also after the folder was looked at again. `folder`: the picked one. `in`: the
 *  folder in it where the sound lies, which has a heading of its own, and none if it's right in the picked one. `only_online`: it
 *  isn't on this Mac, and dawai doesn't fetch it. `length`: in seconds, once it's known. */
export interface SoundInFolder { sound: number; name: string; folder: number; in?: { id: number; name: string }; only_online?: true; length?: number }
/** How long some of those on the screen are, in seconds. Only a WAV, an AIFF and a FLAC say so at their start. The others have none. */
export interface LengthsNow { is: "lengths"; lengths: { sound: number; length: number }[] }
/** With the wrong secret, or from another version, it's a `No`, and then the connection closes. */
export type OfFolders =
  | FoldersNow
  | SoundsFound
  | RowsFound
  | SongsFound
  | InsideSong
  | LengthsNow
  | Answer
  | Refused
  | No
  ;
