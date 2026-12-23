# The seven tools

Exactly what each tool accepts and returns. The ideas are in [agents.md](agents.md). The chief architect settled this on 22 December 2026, after working the five jobs through with fresh agents.

**What agents are told** is in [tools.json](evidence/experiments/seven-tools/tools.json): one introduction and seven descriptions. Start the `tools` crate from those words. Once it exists, its own text is the one that counts, and this page has to match it.

## Rules for all seven

- **Text in, text out.** A reply is plain text, written to be read by an agent that has nothing else. It's never JSON.
- **A refusal is an MCP error result with two parts:** what was wrong, and what to do instead, with the right names listed. For an edit it also gives the step, and "Nothing was changed."
- **An unknown field is refused,** with the ones that exist. So is a value outside its range.
- **Replies say what isn't obvious.** A new clip in the grid isn't playing yet. Removing what's playing leaves the track silent. A launched clip is covering the song. Fresh agents got each of these wrong until the reply said so.
- **All the descriptions together stay under 3,000 tokens,** because every agent carries them all the time. A check counts them. They're about 2,400 now, at four characters to a token.
- **A reply stays under 8,000 characters.** A longer one is cut at a whole item, and says what's missing and which call shows it.
- A call answers within a second, except `look` with a `wait`, `hear`, and `project` when it exports. None takes over 50 seconds. If an export isn't done by then, the reply says so, and `project` with `list` shows how far it is.

### Who's asking

- **`me` is the agent's name.** Its first `look`, without `me`, gives it a free one. Every call after that passes it. `find` works without it, and anything else is refused.
- **Asking for a name with `look` gets it,** new or old. That's how an agent comes back after its memory is cleared, or takes a name the person gives it. If the name was used in the last ten minutes, the reply says so, and how to get another.
- If a person renames an agent, its old name goes on working. Nobody else can take it.
- An agent could claim another's name. dawai trusts them not to.

### Names

| Written | Means |
|---|---|
| `bass` | a track, a macro, a player or a row |
| `bass/filter` | a node on a track, wherever it is in the patch |
| `bass/Answer` | a clip. If several share the name, the one in the grid |
| `bass@17` | the clip on the timeline at bar 17 |
| `section@33`, `tempo@33`, `signature@33` | the one that starts at that bar |
| `bass/filter.cutoff`, `bass.level`, `song.key` | a setting. A macro's name alone is its knob: `energy` |
| `n12` | anything, by its id |

- Capitals don't matter. **If a name still fits two things, it's refused, and the reply lists both with their ids.** It never guesses.
- A name can't contain `/`, `.`, `@` or `|`. Two tracks can't share a name, nor can a track share one with a macro, a player or a row.
- Every track has `level`, `pan` and `mute`. A clip has `loop`, `for` and `from`. A node has `on`. Everything has a `name`. They're set like any setting.

### Values, places and notes

- Values take the units in [node-files.md](node-files.md#the-description): `400 Hz`, `1.2 kHz`, `-6 dB`, `off`, `35 %`, `120 ms`, `2 beats`, `4:1`, `C2`. A plain number is in the setting's own unit.
- A place is `bar|beat`, both from 1. A beat is the signature's bottom number. On the timeline a bar is the song's. In a clip it counts from the clip's start.
- **A note is one line: start, pitch, length, velocity.** `2|3.5 Ab1 .5 v96`. Velocity can be left out, and is then 96. `1/3` and `1+1/3` work. On a track with rows, a row's name can be the pitch.
- **A grid is one line for each row, with one pair of lines `|` for each bar:** `kick |x...x...x...x...|x...x...x..x.x..|`. `x` is 96, `X` is 120 and `o` is 60. A bar has 16 steps, or any number that divides it evenly. Agents can write either. dawai always replies with notes.
- A length is `4 bars` or `2 beats`. A stretch is `17-24`, with both ends in it.

### When

Without `when`, a change lands on the next bar. The moments are in [core.md](core.md#when-changes-land). **Every reply to `edit`, `cue` and `undo` starts with the change's number and when it will be heard:** `#415 lands at bar 33, in 1.97 s.`

## `look`

| Accepts | |
|---|---|
| `at` | A list of things to read in full: any name above, or `macros`, `samples`, `players`, `waiting`, `log` |
| `bars` | Only these bars |
| `try` | The private try, instead of the song |
| `wait` | Up to 50 seconds, until someone else changes something, a ramp ends or a player fails. The reply says which, or that nobody changed anything |

**Without `at` it gives an outline,** in this order:

1. Tempo, key, signature, whether it's playing and where, and who is here.
2. **What others changed since this agent last looked,** one line each: its number, who, the title they gave, and what it did in dawai's own words, such as `Bass/Loop: 4 notes → 16`.
3. Sections and rows.
4. Each track: its nodes in the order sound goes through them, what moves what, its level, and whether it's following the timeline, playing something from the grid, or stopped. Then its clips.
5. Macros, ramps, what's held and by whom, solo, players, samples, and what's waiting to land.

**A value is shown as it is now.** If that isn't what the song has stored, both are given: `57 % now (held by Robin; 35 % in the song)`.

- A setting that several things move shows the total, and names them: `44 % now (moved by Energy; 20 % in the song)`.
- With `at`, a node gives every setting and what moves it. A clip gives its notes. A track gives both. **A player gives its code, which loop it's in, and the notes it's playing in it.**
- Only a reply that told an agent about a change counts as it having seen that change.

## `find`

| Accepts | |
|---|---|
| `for` | A list of searches, in any words |
| `kind` | `sound`, `node`, `note tool`, `sample` or `help` |

- The exact name of a node gives all its settings, with ranges, starting values and choices.
- **Every tool and every kind of step has a help page with an example that works.** A check runs each example. When something isn't found, the reply lists what there is.

## `edit`

Takes one of `steps`, `apply` or `drop`. The rest is optional.

| Accepts | |
|---|---|
| `steps` | A list. All happen, or none |
| `say` | A few words for the log. Without it, dawai writes its own |
| `when` | A moment |
| `try` | Do it in a private try with this name. It's made if there isn't one |
| `apply`, `drop` | Put a try into the song as one change, or throw it away |
| `group` | Edits with the same group undo as one |

**The steps.** What a step is comes from its first word below. `add` and `notes` win over the others, so an `add` can have a `set`, and no step can be read two ways.

| Step | Also takes | |
|---|---|---|
| `add: "track"` | `name`, `sound` | With no sound it's empty |
| `add: "clip"` | `to`, `name`, `loop`, `notes`, and `row`, or `at` and `for` | `over: true` replaces what's in the way |
| `add: "node"` | `is`, `to`, `name`, `after`, `set`, `inside` | It's joined into the sound. Without `after` it goes last. A control isn't joined to anything until it's connected |
| `add: "sample"` | `name`, and `file`, or `render` with `bars` | |
| `add: "player"` | `name`, `to`, `code` | It's tried for two loops first, and refused if it fails |
| `add: "macro"`, `"row"`, `"section"`, `"tempo"`, `"signature"` | `name`, `at`, `bpm`, `then`, `is`, as they need | |
| `set` | | `{setting: value}`, as many as you like. A list setting takes the whole list |
| `notes` | `are`, `also` or `without`, and `bars` | `are` replaces them, in those bars or the whole clip |
| `curve` | `are`, `in` | Points, one a line: `17\|1 400 Hz line`. `in` puts it in a clip. No points removes it |
| `connect` | `to`, `by` | To a setting, a trigger or another track |
| `disconnect` | `from` | |
| `copy`, `move` | `to`, `at` or `row`, `for`, `name`, `over` | A copied timeline clip keeps its length unless you say `for` |
| `remove` | | |
| `shape` | `with`, `amount`, `bars` | A note tool |
| `keep` | `at` | `"last 8 bars"` or `"bars 17-24"` of what was heard. Without `at`, where it was heard. It replaces what's there, and says what |

- **A new thing's name works in later steps.**
- The reply has one line for each step: what it was and what it is now, new ids, and anything that isn't obvious.
- **It's refused if someone else changed the same thing since this agent last looked.** The reply says who and what, and **gives the thing in full as it is now,** so the agent can fit its edit to it. Sending the same edit again replaces theirs. The reply counts as having looked.
- A setting that a person is holding, or a curve is moving, can still be edited. The reply says what's hiding it, and that it won't be heard until then.
- In a try, nothing lands and nobody else hears it. The reply gives the calls that hear it and apply it.

## `cue`

Takes `do`, a list of actions, and `when`. Like an edit, all happen or none.

| Action | |
|---|---|
| `play: true`, `play: "17\|1"`, `stop: true` | |
| `launch: "bass/Answer"`, `launch: "Row 1"` | A row leaves tracks alone where it has no clip |
| `stop: "bass"` | Silent until it's launched or given back |
| `back: "bass"`, `back: "energy"`, `back: true` | Gives a track, a setting or everything back to the song |
| `ramp: "energy", to: "90 %", over: "16 bars"` | From where it is now. Any setting that can be moved |
| `start`, `stop` with a player's name | |
| `solo: "bass"`, `unsolo: "bass"`, `unsolo: true` | |
| `cancel: 415` | Something of the agent's own that's still waiting |
| `stop_agents: true` | Ends everything agents have waiting or running |
| `restart: "bass/phaser"` | A node that failed |

**If a person takes a ramping knob,** the ramp ends there and the knob stays with them. `look` gives the bar, how far the ramp had got, and where the knob is now.

## `hear`

| Accepts | |
|---|---|
| `what` | Tracks, clips or a row, heard together. Without it, the whole mix |
| `bars` | Bars of the timeline. Without it, what's playing now for its next four bars, or a clip's whole loop |
| `note` | One note through one track: `C2 2 v100` |
| `try` | A private try, instead of the song |
| `against` | `song`, or a change's number, for the song just before it |

**It returns numbers with names, one a line, and never a judgement.** The first line says what was heard: these bars, a clip once round, or what's playing now. With `against`, each line is `before → after`, or `(same)`.

| | The first version | Added by the mixing epic |
|---|---|---|
| Each track | notes and their range, silent or not, notes on a kick | loudness, brightness, width, balance |
| Together | peak, clipping | loudness, clashes between tracks and at which beats, timing |
| One note | peak, when it's loudest, how long it rings, which recording plays | pitch, brightness as it starts, at its brightest and once it settles |

- What's held, ramped, launched and soloed counts when it's what's playing now. With `bars` it's the song alone.
- The first version needs nothing from `measure`. A new measurement is a new line, never a new field.
- **Silence says why:** nothing on the timeline in those bars, muted, no recording for that note, or no Notes box.

## `undo`

Takes `change` or `group`, and `when`. With neither of the first two, it's the agent's last edit. An agent can undo only its own. An undone player stops. It's refused, naming who and what, if someone has changed the same thing since. Cues aren't edits: they're stopped, or given back.

## `project`

| `do` | Also takes | |
|---|---|---|
| `list` | | Songs, which one is open, and exports still going |
| `open`, `new`, `copy` | `name`, `anyway` | Refused while someone else is here, unless `anyway` is true |
| `export` | `name`, `what` (`mix` or `stems`), `bars` | Refused if there's nothing on the timeline. The reply gives the file, its length, and any silent bars |

## A player's code

JavaScript with one function, `loop`. dawai runs it before each loop, and what it returns plays instead of the clip's notes. The clip isn't changed.

- **It's given** `n` (which loop, from 1), `random()` (0 to 1, the same each time for the same loop), `notes`, `beats` (the loop's length), `key`, `tracks` (the notes in every track's clip for the whole of this loop, by name, before any player changes them) and `pitch("Ab1")`.
- **A note is** `{at, pitch, length, velocity}`: beats from 0 at the start of the loop, 60 for C4, beats, and 1 to 127.
- **It returns** notes, or `{set: {"filter.cutoff": "400 Hz"}}`. A player on `song` runs every four bars and returns notes for each track it wants to play: `{bass: notes, drums: notes}`.
- Two players never get the same random numbers.
- It can't reach files, the network or the clock. One that fails, or takes too long, is stopped, and its track goes back to the clip.

Whether one kind of player does all four of its jobs is [still to be tried](https://github.com/dawai-app/dawai/issues/21).

## Adding to dawai later

| New | What changes here |
|---|---|
| A node, a sound, a note tool | Nothing. `find` has it from its description |
| A measurement | A line in what `hear` returns |
| Something a person can do | A step or an action, never a tool. It has a help page, and a fresh agent tries it |

**Coming later:** `hear` with `aim`, for reaching a loudness target. The mixing epic adds it.

## The five jobs

The calls that do each one. [jobs.md](evidence/experiments/seven-tools/jobs.md) has them in full, with every reply.

**1. A script that rewrites every part on each loop, and undoes as one thing**
```
edit  {"steps": [{"add": "player", "name": "restless", "to": "song", "code": "function loop({n, random, tracks}) {...}"}]}
      → tried for 2 loops: Drums 35 notes, Bass 16, Chords 12, then Drums 37...
cue   {"do": [{"start": "restless"}]}
look  {"at": ["restless"]}                → the notes in this loop
undo  {}                                  → stopped and gone. The clips never changed
```

**2. A drum kit from samples the agent made**
```
find  {"for": ["how do I make a drum kit"]}
edit  add 4 samples, a track, a Notes box with rows and a sampler inside, and a clip written as a grid: one edit
hear  {"what": ["kit"], "note": "C2 1"}   → plays the recording my kick
hear  {"what": ["kit"], "note": "E2 1"}   → silent. No recording is set for that note
cue   {"do": [{"launch": "kit/Beat"}, {"stop": "drums"}], "when": "4 bars"}
```

**3. A 16-bar ramp, and a person grabs the knob halfway**
```
cue   {"do": [{"ramp": "energy", "to": "90 %", "over": "16 bars"}]}   → from bar 23 to bar 39
look  {"wait": 25, "at": ["energy"]}
      → Robin took energy at bar 31, when Juniper's ramp had reached 62.5 %. The ramp ended there
        Energy 57 % now (held by Robin; 35 % in the song)
```

**4. A new instrument from nodes, then one note of it**
```
edit  {"try": "swirl", "steps": [a track, a Notes box with two saws, a filter and an envelope inside, a phaser, an LFO, two connects]}
hear  {"try": "swirl", "what": ["lead"], "note": "F3 2 v100"}
      → brightness: 500 Hz as it starts, 4000 Hz at 5 ms, 758 Hz once it settles
edit  {"apply": "swirl"}
```

**5. Turning a jam into a song**
```
cue   {"do": [{"launch": "bass/Idea"}, {"stop": "chords"}]}
edit  {"steps": [{"keep": "last 8 bars", "at": "33|1"}]}   → Drums@33, Bass@33. The grid is still playing over the song
cue   {"do": [{"back": true}, {"play": "33|1"}]}
```

## What was tried

A pretend dawai with these tools and no sound ([code](evidence/experiments/seven-tools/)), and twelve fresh Claude Sonnet agents. Each was told only what a connected agent is told.

- **Five agents did one job each. Then the tools were changed, and five more did the same jobs,** with two others sharing one song. Each used 10 to 38 calls. The first five had 8 refusals between them, and the last seven had 6. Everyone got past theirs.
- **The song came out as asked each time,** by its notes and settings. Two things didn't: an export came out too long, because the pretend dawai ignored `bars`, and the first agent with players couldn't see whether they changed anything. Both are fixed.
- **What the first five ran into, now changed:** a new grid clip that wasn't playing, bars that were silent because the music came from the grid, a knob shown as stored and not as it was, a player whose notes couldn't be seen, a copy that came out shorter, `find` refusing `me`, and no help on exporting.
- **Two agents in one song,** one on rhythm and one on harmony, both changing the bass. The second was refused, looked, and wrote its notes to the first one's rhythm. It said that sending the edit again, as the reply offered, would have wiped the other's work. So the reply now shows the notes as they are.
- **What the last seven ran into, now changed:** the refusal above, a `wait` that didn't say what ended it, row names with a space, `energy` refused where `energy.value` worked, a muted track that didn't say so, and a held knob hiding an edit. Only a scripted run has tried these last changes.

## Not proven yet

- **Whether seven tools beat about twelve.** Nobody compared them. That trial comes with the real core.
- Whether agents make good music with these numbers. Loudness and brightness were made up in the pretend dawai.
- Any of it over real MCP, with real sound, with a person really playing, or in a long session.
- Models other than Sonnet. A smaller one may need more help.
- How a very large song reads in `look`.
