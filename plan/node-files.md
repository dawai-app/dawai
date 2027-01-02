# How to write a node

A node is anything that makes, changes or controls sound. **Each one is a single file in the nodes folder,** `crates/nodes/src/all/`. The file is named after the node's `id`. Nothing else has to be edited: no list, panel, tool or save code. Copy the example nearest to what you want.

The chief architect settled this. The kit is `crates/kit`. The two nodes on this page are the real ones, and a test checks they match. So are the files in the table.

| To write | Start from |
|---|---|
| A control that moves by itself | **LFO,** below |
| An effect, with a trigger or a number to show | **Compressor,** below |
| A sound that plays notes, and a setting another sound can move | [saw.rs](../crates/nodes/src/all/saw.rs) |
| A control that has to be right for every sample | [envelope.rs](../crates/nodes/src/all/envelope.rs) |
| An effect with a setting that moves fast | [filter.rs](../crates/nodes/src/all/filter.rs) |
| Something that plays recordings, with a list | [sampler.rs](../crates/nodes/src/all/sampler.rs) |
| Something with one recording, and its own random numbers | [grains.rs](../crates/nodes/src/all/grains.rs) |
| An effect that makes the sound late | [limiter.rs](../crates/nodes/src/all/limiter.rs) |
| An effect with a switch drawn on the timeline | [stutter.rs](../crates/nodes/src/all/stutter.rs) |

## A control: the LFO

```rust
use kit::*;

choices!(Shape: Sine, Triangle, Saw, Square);

node! {
    id: "lfo", name: "LFO",
    about: "Moves a setting up and down in a repeating shape, such as a wobble. In a Notes box it starts again with each note. On a track it goes on, the same for every note.",
    takes: [],
    gives: Control,
    settings: {
        shape: Choice(Shape) = Shape::Sine, "The wave: the shape of each cycle.";
        cycle as "Rate": Beats(0.0625..64.0) = 4.0, "How long one cycle lasts. For a slower movement, draw a curve along the song. A Free LFO can go slower too, but begins again when the song starts or loops.";
        start: Percent(0.0..100.0) = 0.0, "How far into the cycle it begins.";
        depth: Percent(0.0..100.0) = 100.0, "How much of the movement comes through.";
    }
}

/// What it remembers between blocks.
pub struct State<const V: usize> {
    turning: Turning<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(_: SampleRate) -> Self {
        State {
            turning: Turning::new(),
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        // Worked out from the beat, so it never drifts. Changing `cycle` doesn't make it jump.
        let turn = self.turning.turn(io, set.cycle.end());
        let x = (turn + set.start.end() / 100.0).fract();
        let shape = match set.shape.end() {
            Shape::Sine => (x * TAU).sin(),
            Shape::Triangle => 1.0 - ((x + 0.25).fract() - 0.5).abs() * 4.0,
            Shape::Saw => x * 2.0 - 1.0,
            Shape::Square => x.below(0.5).pick(Wide::ONE, -Wide::ONE),
        };
        io.control = shape * set.depth.end() / 100.0;
    }

    /// A new note begins on a voice that played another one.
    fn clear(&mut self, which: Which<V>) {
        self.turning.clear(which);
    }
}

#[test]
fn lines_up_with_the_beat() {
    let lfo = Try::node("lfo").set("cycle", 4.0);
    assert_near(lfo.control_at_beat(1.0), 1.0); // a quarter of the way: the top
    assert_near(lfo.control_at_beat(3.0), -1.0); // three quarters: the bottom
    assert_near(lfo.jump_to(1_000_001.0).control_at_beat(1_000_003.0), -1.0); // as exact after days of music
}

#[test]
fn never_drifts_or_jumps() {
    let lfo = Try::node("lfo").set("cycle", 4.0);
    let long = lfo.play(120.0).control; // a minute, played all the way through
    assert_near(*long.last().unwrap(), 0.0); // where it's steepest, so 3 ms out would show
    let changed = lfo.then(5.0, "cycle", 1.5).play(12.0).control;
    assert!(changed.windows(2).all(|w| (w[1] - w[0]).abs() < 0.02));
}
```

## An effect: the compressor

A sidechain is only this node with another track connected to `trigger`.

```rust
use kit::*;

node! {
    id: "compressor", name: "Compressor",
    about: "Squashes a sound: turns it down when it, or its trigger, gets loud. With another track as its trigger, that's pumping.",
    takes: [sound, trigger],
    gives: Sound,
    settings: {
        threshold: Db(-60.0..0.0)    = -18.0, "How loud before it acts.";
        ratio:     Ratio(1.0..20.0)  = 4.0,   "How hard it turns down.";
        attack:    Ms(0.1..200.0)    = 10.0,  "How quickly it turns down.";
        release:   Ms(5.0..2000.0)   = 120.0, "How quickly it lets go.";
        makeup:    Db(0.0..24.0)     = 0.0,   "Turns the result back up.";
    }
    shows: {
        turned_down: Db(0.0..24.0), "How far it's turning down now.";
    }
}

pub struct State<const V: usize> {
    rate: SampleRate,
    /// How far it's turned down now, in dB.
    cut: Wide<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            cut: Wide::ZERO,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let down = self.rate.glide(set.attack.end());
        let up = self.rate.glide(set.release.end());
        // Once it's all but back it stays there. Ever smaller steps would be slow to work with.
        let back = self.cut.unless_tiny().above(0.0);
        let up = back.pick(up, 0.0);
        for i in 0..BLOCK {
            // With nothing connected to `trigger`, it listens to its own sound.
            let heard = io.trigger.map_or(io.sound[i], |t| t[i]).loudest();
            let over = (heard.to_db() - set.threshold.at(i)).max(0.0);
            let want = over - over / set.ratio.at(i);
            let speed = want.above(self.cut).pick(down, up);
            self.cut = self.cut + (want - self.cut) * speed;
            io.sound[i] = io.sound[i] * (set.makeup.at(i) - self.cut).from_db();
        }
        io.show(Shows::turned_down, self.cut);
    }

    fn clear(&mut self, which: Which<V>) {
        self.cut.clear(which);
    }
}

#[test]
fn the_trigger_turns_the_sound_down() {
    let quiet = Try::node("compressor").sound(0.05);
    assert_near(quiet.level(), 0.05); // below the threshold: untouched
    let pushed = quiet.trigger(1.0); // 18 dB over, at 4:1
    assert_near(pushed.level(), 0.05 * 10f32.powf(-13.5 / 20.0));
    assert_near(pushed.play(4.0).shown[0], 13.5);
}

#[test]
fn attack_is_how_quickly_it_turns_down() {
    let loud = Try::node("compressor").sound(1.0).set("release", 2000.0);
    assert_near(loud.set("attack", 1.0).play(0.5).shown[0], 13.5); // there within a quarter of a second
    assert!(loud.set("attack", 200.0).play(0.5).shown[0] < 10.0); // still on its way
}
```

## The description

From the `node!` part alone, dawai makes the panel, what `find` tells agents, automation, saving, range checks and most tests. In this order:

| Part | What it says |
|---|---|
| `id`, `name`, `about` | `id` is saved in songs, so it never changes. `name` can |
| `takes` | Any of `sound`, `trigger` and `notes` |
| `gives` | `Sound`, `Control`, or `Control(fast)` for one that gives a value for every sample |
| `runs: Once` | Only for a node that would be wasteful inside a Notes box, such as an echo, or no use there, such as a `feed`. Leave it out otherwise |
| `delays: 3.0 ms` | Only if its sound comes out late. Everything else is kept in time with it. It stays the same whatever the settings, and while the node is off |
| `late_on_purpose: true` | Only for a node that's there to be late, such as a delay: nothing else is kept in time with it. It's a promise that nothing from its sound input leaves within 1 ms, whatever its numbers are, but for a trace up to 6 samples sooner, from reading between samples. Only following the note, in a Notes box, may make it shorter. Sound may go round through such a node, by cables from after it, so a node with it needs the chief architect's word first. An effect that lets the plain sound through can't have it |
| `only_sends: true` | Only for a node that does nothing but send sound on, such as `feed`. A send left going nowhere is removed |
| `holds_nodes: true` | Only for the Notes box: other nodes go inside it, and the engine does its work. The shared tests refuse it on any other node |
| `settings` | Each has an id, which never changes, in small letters, digits and _. Then a unit, a range, a starting value and one plain line of help. `fast` after the range lets a sound move it |
| `list` | One setting that's a list, such as a sampler's recordings. Its values can be set, not moved |
| `shows` | Numbers it sends to its panel, each with a unit, a range and one line of help. The range says what a full meter is: a number outside it is drawn at the end. The engine only passes them on while a window shows the node: the least and the most since the last look, over the voices that sound. Or for `hear`, which tells agents what each usually was, the least and the most. So its name has to make sense there with nothing drawn. They can be dropped, and never go in the song. 8 at most |
| `test_with` | What to set so that the shared tests hear it work, such as `hold` for a stutter |

`list`, `shows` and `test_with` go below `settings`, in that order. None of the parts from `settings` on needs a comma after it. If one is in the wrong place, the build says which has to move, and where to. A stutter that's only heard while it holds ends like this:

```rust
    settings: {
        hold: Switch = false, "Whether it repeats.";
    }
    shows: {
        place: Percent(0.0..100.0), "How far through the slice it is.";
    }
    test_with: { hold: true }
}
```

**A setting is shown as its id in words,** such as "Turned down" for `turned_down`. Where musicians know it by another name, that stands beside the id, as in the LFO's `cycle as "Rate"`. The window, History and what's read aloud then say "Rate". Songs, agents and the node's own code keep the id, and `find` tells agents the name once. So a shown name can change, and an id can't. No two settings of a node may be shown with the same name. [look.md](look.md) has the names, under "Words".

**`test_with` is for the node's own tests too,** not only the shared ones: `Try::node` starts with it already set. To test the node without it, set it back: `.set("hold", false)`.

**Once the owner has a copy of dawai with a node in it, what songs rely on never changes:** its id, what it `gives`, and its settings' ids, units and starting values. The same goes for the names of a choice and their order, and for a list's id and its values. A song stores only what was set, so an old song would sound different. To start new songs elsewhere, change the sound that uses the node. For anything else, add a new setting beside the old one.

**Some things can only grow,** so that every value and cable in an old song still fits. A range can get wider, never narrower. But a `Level`'s lowest can't move at all, because it means off. An input or `fast` can be added, never taken away. `runs: Once` can be taken out, never added. New nodes, new settings and new choices at the end are fine.

**Until a copy with it has been handed to the owner, a node may still change in all of this,** in a pull request that names each change and updates what uses the node. Nobody can have saved a song with it yet. Each copy that can save gets a tag, such as `copy-2026-12-24`, on the commit in main it's built from. Whoever makes the copy pushes the tag first, and builds from the tag.

`./check full` holds this: `checks/full/nodes-keep-old-songs` builds the nodes from the newest copy before the branch began and from the branch, and compares what they say about themselves. With no copy yet, main counts as one. It names the nodes that no copy has yet and that the branch changes. Its switch `HELD` is on, and it's never turned off again: the check fails if it's off while `crates/dawai` uses `song`'s `saving`, where all opening and saving is. If the nodes can't be compared, it fails too.

**Numbers are always in the real unit.** 4 beats is 4 in the file, in the song, on the panel and to an agent. Nothing is secretly 0 to 1.

**The unit says everything about how a setting behaves,** so there's one table to follow and no rule per setting:

| Unit | Written | A cable moves it by | Scale |
|---|---|---|---|
| `Hz` | 800 Hz, 1.2 kHz. A note is read too: F1 | semitones: `+7 st` | by octaves |
| `Semitones` | +7 st | semitones | even |
| `Db` | -6 dB | dB | even |
| `Level` | -6 dB, and its lowest is "off" | dB | even |
| `Percent` | 35 % | points: `+20 %` | even |
| `Ms` | 120 ms, 1.5 s | times, always above 0: `x2`, `x0.5` | by doubling |
| `Beats` | 0.5 beats, 2 beats. A beat here is always a quarter note | times | by doubling |
| `Ratio` | 4:1 | times | by doubling |
| `Count` | 3 | whole steps | even |
| `Pitch` | C1. 60 is C4 | can only be set | by note |
| `Choice`, `Switch`, `Sample`, and `Text` in a list | its name | can only be set | – |

- **A range in `Hz`, `Ms`, `Beats` or `Ratio` can't start at 0,** because doubling 0 goes nowhere. The build stops and says so. For "none", start at something too short to notice, such as 0.1 ms.
- The kit rounds a `Count` after everything that moves it, so a node only gets whole numbers. So a `Count` can't be `fast`, and the build says so.
- A `Sample` can be a setting or be in a list. Either way it's `None` while nothing is chosen or it's still loading: be silent. It's a whole recording or one slice of one, and the node can't tell which. It has its `sound`, its `rate`, the note it was recorded at (`root`), how many `beats` it lasts if that's known, and which samples it `loops` from and to, if any. A slice has no loop. A slice's `sound` goes on for up to 1 ms past its `beats`, to fade out, so the two don't give its exact speed.
- **A cable's amount can be as much as from one end of the range to the other,** either way: ±120 st for 20 Hz to 20 kHz. So when a range grows, the amounts in old songs still fit.
- Knobs, ramps, straight lines in automation and cables all follow the scale. So a ramp from 100 Hz to 6,400 Hz passes 800 Hz halfway.
- A setting whose range crosses zero has its centre there.
- Values are written with up to six digits, as songs keep them, so what's shown is what's stored.
- **A mistake in this part stops the build,** and the message names the setting and shows how it's written.
- **The names of a `Choice` are saved in songs just as the panel shows them,** so they never change, and new ones go at the end. Each starts with a capital. One of several words is written `choices!(Until: LetGo = "Let go", TheEnd = "The end");`. The build refuses an empty name, one with a space at either end, and two that differ only by capitals.
- **`Level` reaches the node as a multiplier,** 0 when it's off, so silence is really silent. `Db` reaches it in dB.

## The code

- `State` holds what the node remembers. `new` is the only place memory is reserved. `run` handles one block of 32 samples.
- **`Wide` is one number for each voice.** Write the maths once and it works for one voice or eight. Whether a node is inside a Notes box decides which, so the file doesn't mention it.
- **Settings.** `set.ratio.at(i)` is the value at one sample, sliding smoothly. `set.cycle.end()` is the value at the end of the block. Automation, LFOs and macros are already in both: a node never knows what's moving it.
- **Switches and choices change on the exact sample,** with `.at(i)`. Inside a Notes box they change where a voice's own block starts, and a note starting right on the change has the new value. Where a wait of under a millisecond doesn't matter, as with an LFO's shape, `.end()` is enough. **A number that steps slides over about 5 ms, so it doesn't click.** It's done for every setting, so no node needs a fade of its own for this. A step the engine sees coming, such as a point in a curve, is there by the start of the block it falls in, so what starts on that beat gets the new value from its first sample. One it can't see coming, such as a turned knob, begins when it comes, and so does `Try`'s `.then`. A setting that's changed again within 40 ms, as by a hand on a knob, slides from one change to the next. For a `Level` it's what it multiplies by that slides, so "off" still ends in real silence. `Count` and `Pitch` change at once, like choices. What a cable brings stays quick: it slides over one block, under a millisecond. The start of playback and a new note begin at their value.
- **A switch has a fade ready-made,** for what would click if it changed at once: `set.mute.fade(i)`. It's a number for each voice, 0 while the switch is off and 1 while it's on, and takes 5 ms from one to the other. It follows the same rule as a number that steps, so a change seen coming is over by the start of its block, and a new note begins with it already there. So [mute.rs](../crates/nodes/src/all/mute.rs) is only `io.sound[i] * (1.0 - set.mute.fade(i))`, and remembers nothing. `.at(i)` still changes on the exact sample. Use that one to start something, such as a stutter. A choice has no fade.
- **A control gives a number from −1 to 1,** in `io.control`, or in `io.controls[i]` if it's fast. How far that moves something is on the cable. **A control that moves by itself has a `depth`,** so that something else can move how much it does.
- **Notes.** `io.note` has the `number` of the key that was played, the `pitch` in semitones with glides already in it, the `velocity` from 0 to 1, whether it's `held`, and `luck`, a random number that stays the same for the whole note. `since` is how many seconds of the note had gone by when it began to sound: 0, unless the song starts or goes back partway through a held note, or a clip is trimmed into one. `io.started` marks voices whose note begins in this block. Outside a Notes box, all of this follows the newest note. Choose a recording by `number`, and play it at `pitch`. **A node that plays something from its beginning starts `since` into it,** as the sampler and the envelope do. A saw needn't.
- **A note starts on the exact sample without the node doing anything.** The engine runs a voice in blocks counted from its own start, and puts the result in the right place. So what comes from outside the box, such as a curve, an LFO or a trigger, can reach a note that's already sounding up to 0.7 ms late. A switch can also be that much early. A note's own start is exact, and it begins with every setting where it is at that moment, except that a fast control from outside is that late there too. A legato note that slides on isn't a new start: its slide begins up to 0.7 ms after the note does.
- **Letting go is known at the next block,** at most 0.7 ms late, counted from the note's own start. So it's the same every time.
- **A voice is used again for later notes, so a node must forget the last one.** Do that in `clear`. The engine calls it before every new note inside a Notes box, once the old note has faded. It isn't called, and `io.started` isn't set, when a legato note slides on. It isn't called when the song jumps, or outside a Notes box, so echoes ring out. A node that remembers nothing leaves `clear` out.
- **What remembers sound has to get to exactly 0.** A sound that dies away never does by itself, and some processors take up to 15 times as long for numbers that small. So at the end of `run`, once a block, a node calls `filter.settle()` for each `Filter`, and `line.settle()` for each `Line` in which sound goes round without being put to 0 on the way. That puts to 0 what's nearer to it than 1e-20 (-400 dB), and leaves the rest as it was. Sound in numbers of its own goes through `x.unless_tiny()`, at the same place. A test looks into the lines and filters of every node that takes sound. **It can't see a node's own numbers,** so check those by hand, and also what isn't a sound but is on its way somewhere for ever, as the compressor's `cut` is.
- **`io.came` is what comes round** to a node that's `late_on_purpose`, by cables from after it, and it's empty when nothing does. It comes too late for this block, so it says for each sample how far back it belongs: put it there with `Line::add`, and let nothing leave nearer than `nearest`. It's all that comes round, added up, so what keeps a loop from growing without end belongs there. `delay.rs` is the only one.
- **`io.jumped` says the song's place jumped** just before this block: it started, someone moved it, or a loop over part of the song went round. A clip looping isn't a jump. Inside a Notes box it's never set, because the note's own age goes on. Most nodes don't need it.
- **A voice ends by itself:** the Notes box fades it once the note is let go. A node with nothing left to play sets `io.finished`. **A node that's sure to get there while the note is held says so with `io.will_finish`,** from the voice's first block on, as the sampler does for a recording that doesn't loop. It's off unless it's set. The box needs it for `until` at `The end`. It's asked in every block and may turn to no, as when a loop goes round for the first time: if the key is up by then, the note is let go in the next block.
- **Place.** `io.age.turn(cycle)` is how far through a cycle it is since the note began, or in the song outside a box. `io.song` is always the song. A cycle that may change length keeps a `Turning`, as the LFO does. **Never add up beats yourself:** that LFO was 109 ms out after an hour.
- **A time in beats moves smoothly.** Turning it, or gliding the tempo, makes no click and no cut, and what already rings goes on.
  - **For a distance back in time, such as an echo's, it's counted in beats that have gone by.** The kit does the counting: keep a `Passed`, and ask it with `line.back(&passed.ago(beats, i))`. Every repeat then lands on its beat, whatever the tempo did meanwhile. It goes on when the song stands still, and a jump doesn't touch it. A `time` that's turned is still the node's own to move slowly. Never work the distance out from the tempo of the moment: that crackles.
  - For a cycle, keep a `Turning`.
  - For something that starts again on the beat, smooth over the step, as the stutter does.
- `io.random()` gives a number for each voice, and `io.random_for(v)` for one. They're the same every time for the same node, note and place, and one note never changes another's. Nothing else may be random. **Use it for choices and movement,** such as scatter or drift.
- **`io.random_at(v, count)` is for what counts by the song or the note,** such as a new value on each beat. The same count always gives the same number, wherever the song is started from, where `io.random()` goes by the block. For a second number at the same count, use twice the count, and twice the count and one more.
- **`io.noise()` is for noise that's heard,** such as a hi-hat's: ask at least once for every sample, and again for each side if they should differ. Made with `io.random()`, noise is 3 dB quieter at 96,000 samples a second, because it's spread over twice as many pitches.
- `io.trigger` is empty when nothing is connected. The node decides what to do then.
- **A recording is read with a `Reader`,** made in `new`. `reader.read(audio, at, speed)` gives left and right, where `at` is a place in the recording's own samples, as an `f64`, and `speed` is how many of them each step goes on by. It adds no wrong notes: what would be too high to play is taken out first. On a whole sample, at a speed of 1, it's exactly that sample, and outside the recording it's silent. `reader.read_round(audio, at, speed, loop)` does the same for a recording with a loop: `at` goes on past the loop's end, and `Reader::back_round` brings it back when that can't be heard. A speed below 0 reads backwards, round a loop too. `reader.read_held` stays at the recording's first or last sample beyond its edges, for a fade there without a click. [sampler.rs](../crates/nodes/src/all/sampler.rs) uses all three. Work out speeds and levels for all voices at once, before going through them one by one: that halved what the sampler costs.
- `io.show` sends a number to the panel. Inside a Notes box, the panel gets the newest note's.

**What most nodes use** from `Wide`, `Stereo` and `SampleRate`:

| Written | What it gives |
|---|---|
| `Wide::ZERO`, `Wide::ONE`, `Wide::all(x)` | The same number for every voice |
| `a + b`, `a * 0.5`, `1.0 - a` | Maths on each voice's number, with another `Wide` or a plain number |
| `a.max(b)`, `a.min(b)`, `a.abs()`, `a.sin()` | The same as for a plain number, for each voice |
| `a.fract()` | The part after the point, from 0 up to 1. This is what keeps a cycle going round |
| `a.above(b)`, `a.below(b)` | Yes or no for each voice: a `Which` |
| `which.pick(yes, no)` | `yes` for the voices that are, `no` for the rest. Use it where you'd write `if` |
| `a.clear(which)` | Puts these voices back to 0 |
| `a.unless_tiny()` | 0 for what's nearer to 0 than 1e-20, and the rest as it was. For a `Stereo` too |
| `a.to_db()`, `a.from_db()` | How loud in dB, and dB as what to multiply by |
| `a.to_hz()` | A pitch in semitones, such as `io.note.pitch.at(i)`, in Hz |
| `pan.far_side()` | For a pan from -100 to 100: what to multiply the left by, and with `(-pan)` the right. Only the far side is turned down |
| `a.pow2()` | 2 to this power: `(semitones / 12.0).pow2()` is what to multiply a pitch by |
| `io.sound[i] * a`, `one + other` | Turns a sound up or down, and mixes two |
| `Stereo::both(a)`, `Stereo::SILENCE` | The same on both sides, and nothing on either |
| `sound.loudest()` | How far from silence the louder side is |
| `sound.each(\|side, x\| ...)` | Does the same to each side. `side` is 0 for left and 1 for right |
| `rate.samples(ms)` | How many samples last this many ms, as a whole number. `ms` is a plain number |
| `rate.glide(ms)` | How much of the way to go in each sample, to move smoothly: `now = now + (want - now) * glide`. `ms` is a `Wide` |

**`glide`'s time isn't when it arrives.** After that many ms it's about two thirds of the way there. After three times as long it's all but there. For something that has to end on time, count with `rate.samples(ms)`.

The rest is in `crates/kit/src/wide.rs`.

**Shared sound,** from `crates/kit/src/sound/`. Use these before writing your own: they're quick, and have been measured.

| Written | What it is |
|---|---|
| `Saw::new(rate)`, then `saw.next(hz)` at every sample | A saw without harsh wrong notes high up. `saw.begin(which, turn)` starts these voices somewhere in the cycle. [saw.rs](../crates/nodes/src/all/saw.rs) uses it |
| `Sine::new(rate)`, then `sine.next(hz, ahead)` | A sine. `ahead` pushes it that many turns on in its cycle at each sample, or back, and 0.0 leaves it alone. With another wave there, that one shapes it and it stays in tune. `begin` is as the saw's |
| `Triangle::new(rate)`, then `triangle.next(hz, ahead)` | A triangle without harsh wrong notes, in step with the sine. Like the saw it's one sample late |
| `Square::new(rate)`, then `square.next(hz, width, ahead)` | A square that's high for `width` of its cycle, which can move at every sample. Always 0 on average, so a narrow one reaches further up than down: `2 - 2 * width` and `-2 * width`. One sample late too |
| `x.sin_turn()` | The sine of so many whole turns: 0.25 gives 1. Much quicker than `x.sin()`, and within 5 millionths up to a few turns. It's less exact further on |
| `Clip::new()`, then `clip.soft(sound)`, `clip.hard(sound)` or `clip.fold(sound)` at every sample | Pushes a sound too hard, for a drive. Turn it up first. `soft` rounds the tops off, `hard` cuts them off, and with `fold` what goes over the top comes back down. None ever passes 1, and a quiet sound goes through as it came. It comes out one and a half samples late. Clear it in `clear` |
| `Edge::new(rate, hz, peak)` | Where a filter splits, and how high it peaks there: 0.707 is flat. Make it at every sample if it moves, or once if several filters share it |
| `Line::new(samples)`, then `line.push(sound)` at every sample | The last stretch of a sound, for echoes. `line.ago(n)` is the same whole number of samples back for every voice. `line.between(n)` has a distance for each voice, smooth between samples, for a chorus. `line.finely(n)` keeps the highs too, for what goes round many times, such as a plucked string: 6 samples back at the nearest, and it costs more. Clear it in `clear` |
| `Passed::new(rate, 4.0)` for up to 4 beats, then `passed.next(io)` once in every block and `passed.ago(beats, i)` at a sample | How long ago something was in beats, for `line.back`. Make the line with `Line::new(passed.longest())`: that's enough at the slowest tempo there is. There's nothing to clear |
| `Peaks::new()`, then `peaks.next(&io.sound)` once a block | How loud the sound gets, its peaks between samples too. The answers are `LATE` samples late. [limiter.rs](../crates/nodes/src/all/limiter.rs) uses it |
| `Filter::new()`, then `filter.next(sound, &edge)` at every sample | Gives `low`, `band` and `high` together, for an EQ, an echo or a room. However quickly its edge moves, it can't run away. Call `settle` once at the end of `run`. Clear it in `clear`. [filter.rs](../crates/nodes/src/all/filter.rs) uses it |

**Not allowed**
- Using anything outside the kit, including other nodes and `std`. The build stops and says so. So tests are written straight in the file, with no `mod tests`. If two nodes need the same maths, it goes in `crates/kit/src/sound/`, with the chief architect's yes.
- Reserving memory, waiting, or reading files in `run`. Every test fails if it reserves any.
- Knowing about tracks, clips, agents or the app.

## Tests

`crates/nodes/src/every_node.rs` never names a node, and checks every one:
- each setting, choice, list value and input changes something, and so does everything that can be moved
- levels stay sane, and the numbers it shows change
- the same input gives the same output, and it's as late as it says. With `late_on_purpose`, nothing leaves within 1 ms, outside a Notes box
- a note sounds, shows and ends the same whatever its voice played before, and whether it's alone or one of eight
- one note never changes how another sounds, what it shows or when it ends
- a `fast` setting is used at every sample
- a control that moves by itself has a `depth`
- with three entries in its list, each one matters
- it has the same pitch, length and level at 96,000 samples a second as at 48,000.

**What does nothing at first is tried again in use:** with music on its trigger and every other `fast` setting moved, with each of its choices, and then in a Notes box. That's for settings and inputs. What's in a list is only tried with each of the list's own choices. If a setting, or a value in a list, only counts with certain choices, its help has to name one of them, such as "With Hit: how loud its trigger must be." If it only counts in a Notes box, its help has "in a Notes box" in it.

**What the last one can't notice:** a time shorter than about 3 ms or longer than the 1 s test, a small difference in pitch or level (under 3 dB around any pitch), anything only above about 6 kHz, and most of what a node's own random numbers hide. It plays no more than one setting away from the starting values. So test a time or a pitch that matters at another rate yourself, with `.rate(96_000.0)`.

**Add one or two tests for what makes this node itself,** using `Try`: `.set`, `.note`, `.sound`, `.wave`, `.trigger`, `.trigger_wave`, `.moves`, `.then` (a step at a beat), `.entry`, `.no_sample`, `.recording` (your own in place of the test one, such as a short slice), `.glides_from`, `.partway` (the song starts partway through the note), `.note_begins` (outside a Notes box, and the note begins at this beat, with the node already running), `.jump_to`, `.bpm`, `.bpm_to` (the tempo glides from one beat to another, or steps), `.rate`. The shared tests can't know which way round things go: a compressor with its attack and release swapped passed them all. Break the node once to see your tests fail.

**To test a time, count samples.** `Try` plays 48,000 of them a second unless the test says otherwise, with `.rate`, so 1 ms is 48. It plays 120 beats a minute, so a beat is half a second, or 24,000 samples. `.play(beats)` returns a `Heard`:

| In it | What it is |
|---|---|
| `sound`, `right` | The left side and the right side, one number for every sample |
| `control` | What a control gave, for every sample. One that isn't fast gives the same for a whole block |
| `shown` | The last numbers it sent to its panel, in the order of `shows`. `all_shown` has them for every block |
| `loud(from, to)`, `hz(from, to)` | How loud the left side is between two beats, and its pitch if it's one plain tone |
| `finished` | The first sample of the block where it set `io.finished`, if it did |

**`assert_near` means within 0.01,** whatever is being compared. For a sound that's only 40 dB down, so it can't tell quiet from silent. For silence, compare with exactly 0: `assert!(heard.sound.iter().all(|x| *x == 0.0))`.

**What `Try` can't do,** such as a recording that loads during a note, goes in `crates/nodes/tests/beyond_try.rs`. That's also where a node is held to a meter from outside.

To check one node:

```
NODE=lfo cargo test -p nodes --lib -- lfo:: every_node::
```

## Hear it, and what it costs

```
cargo run --release -p nodes --example hear -- compressor threshold=-30 ratio=8
```

This works for any node, with nothing to add for a new one. It writes four seconds to `target/hear/compressor.wav`, and prints how many ns one voice takes for each sample, and eight together.

- **Settings** are written `id=value`, with the number alone in the setting's own unit. A choice or a switch goes by its name: `shape=saw`, `hold=on`. Quote a name of several words: `"until=the end"`. Any you leave out are as `test_with` says, or where they start.
- **What it's given** depends on what it `takes`: music, a kick on every beat of its trigger, four notes one after another, or all of them. A control moves a steady tone up and down, so you can hear it.
- **The cost** is with its settings standing still. Without `--release` it means nothing, and the command says so. A busy computer makes it higher, so run it again if it surprises you.
- The Notes box only holds other nodes, so by itself there's nothing to hear.

## Nodes that are part of the core

| Node | What it is |
|---|---|
| `notes` | The Notes box: it holds nodes and runs them once for each note. Its description is in the kit, and the engine does its work |
| `in`, `out` | Where a track's sound arrives and leaves |
| `mute`, `level` | On every track. `mute` has a switch, `mute`, and turns the sound down by that switch's own fade. `level` has a `level` and a `pan`. Pan only turns the far side down, by a quarter of a cosine, so the middle leaves the sound untouched |
| `feed` | A `level`, for sending a track to another one |
| `macro` | One knob, `value`, that can move anything |

**`mute` and `level` can go inside a Notes box.** The others run once, so they can't.

**The Notes box's settings:** `voices`, `play` (`Poly`, `Mono`, `Legato`), `glide` (its shortest, 0.1 ms, means none), `lowest` and `highest` note, `until` (`Let go`, or `The end` for drums), `velocity` (how much it changes the loudness; a note at 127 is always at full loudness), and an envelope for the loudness of each voice: `attack`, `decay`, `sustain`, `release`. Its list is `rows`: `name`, `note`, `choke` (0 means no group).

- **`Mono`** plays one note at a time. A new one takes the place of the old, which fades in 5 ms, and starts afresh. Letting go of it brings nothing back.
- **`Legato`** does too, but a note that overlaps the last one slides on in the same voice: its sound and envelopes carry on, and only the key, pitch and velocity change. Its loudness slides over 5 ms. `luck` and `since` stay the first note's. Letting go of the newest goes back to an older one that's still held, with its pitch and velocity. **Notes that only touch don't slide,** so a plucked line written end to end is heard on every note.
- **`glide`** is a straight line in semitones that takes exactly its time, from the last note's pitch. In `Poly` and `Mono` it's there even if the last note has been let go; in `Legato` only when they overlap. The first note after a start or a jump has none.
- **With `until` at `The end`, letting go does nothing while the sound is sure to end by itself.** That's decided for each voice, by the nodes in the box that make sound and take none in, and whose sound reaches the box. While all of them say `io.will_finish`, the note plays until all of them have said `io.finished`, and then fades in 5 ms. If even one doesn't, such as a saw or a looping recording, the note ends when it's let go. A stop or a jump still lets go of everything.
- A new note in a choke group ends the others in it, in every Notes box on the track. So a closed hat can have its own box and still cut off an open one. They fade in 5 ms from the new note's exact sample. Notes written on the same tick don't cut each other off, and a note only chokes if its own box plays it.
- Rows only name keys and give them groups. A key without a row still plays. If two rows have the same key, the first counts.

**Voices.** The engine keeps eight more than `voices` says, so a new note is never late because an old one is fading.
- With all of `voices` in use, a new note takes one: the quietest of those already let go, or else the oldest. That one fades in 5 ms where it is, while the new note starts on its exact sample in a spare one. If every spare is still fading, the one nearest to silent is cut.
- Voices run in groups of eight, and a group with nothing sounding costs nothing. So the spare ones cost memory, and time only while they fade. On this Mac on 23 December, a saw through a filter that an envelope opens took 0.6 % of a core for up to 8 notes held and 4.8 % for 64, or 6.4 % with all eight spares always fading.
- At `velocity` 100 %, a note's loudness is its velocity squared: -4.9 dB at 96, and -11.9 dB at 64.
- **Starting partway through a held note plays the rest of it.** The sampler and both kinds of envelope are where they'd be by then, worked out from the settings they have at that moment, and the box brings the note in over 5 ms. One that would already have been let go stays silent.
  - **So does one that another note had cut off by then,** by a choke group or in `Mono`: what sounds after a start, a jump or a loop's return is what would sound had the song played up to there. For a launched clip that's from its own beginning. It goes by where `play`, `lowest` and `highest` are at that moment, also if they've moved since. Each box looks back over at most 512 notes, some 10 bars of a busy drum track. A held note that this doesn't settle sounds.
- **A clip that's cut sounds the same.** Where one clip ends and the next follows straight on, a held note goes on if the next has the same one: the same key, written to begin at the same place. It takes the end it has there.
- `luck` comes from the box, the key and where in the song the note is written. So everything in the box has the same for one note, and a clip that's cut in two sounds as it did.
- A control in a box that moves something outside follows the newest note, and stays where it was once that note is over.

## A hand-made panel

The panel made from the description always works. If a node deserves better, add `app/panels/<id>.tsx`. It's found by its name. It's given the settings, where each is being moved to, the numbers in `shows` and the outline of a recording, and it sends the same edits a knob does. The node file doesn't know about it.

## Not proven yet

- Finding every node in an optimised build on the Mac. It works in the sandbox, and `./check full` tests it wherever it runs.
- Checking one changed node within 5 s, once there are 150. On a very busy Mac it took 4.6 to 9.4 s, nearly all of it building.
- **Speed.** A voice of five stereo nodes, its filter moved every sample, took 11.5 ns a sample in the sandbox: about 1,800 voices on one core. The filter was the dearest, at 4.9 ns. The real nodes, for each of eight voices on 23 December: filter 3.2 ns, where the throwaway one took 4.8 in the same minute, saw 3.7 (from 2.0, for fewer wrong notes high up), envelope 1.3, sampler 12 to 14 (9.8 for one voice by itself), or up to about 6 more in a loop of under 50 samples (since #300 each is about 5 % more for one voice and 13 % for eight, and 20 to 30 % more while it goes round a loop made in the sampler or plays backwards), compressor 5.6, grains 26 (it reads its recording twice). The limiter, which runs once, takes 16.8, and the stutter 3.8 while it's held.
- A drawn shape, for a custom LFO. A list should hold it.
