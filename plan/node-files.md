# How to write a node

A node is anything that makes, changes or controls sound. **Each one is a single file in the nodes folder.** Nothing else has to be edited: no list, panel, tool or save code. Copy one of the two examples below.

**This is a starting point.** Both examples build and pass their tests, against a small stand-in for the kit. The chief architect can change the format. The idea has to stay: one file, with everything else made from it. Once the real kit exists, this page has to match it.

## A control: the LFO

```rust
use kit::*;

choices!(Shape: Sine, Triangle, Saw, Square);

node! {
    id: "lfo", name: "LFO",
    about: "Moves a setting up and down in a repeating shape.",
    takes: [],
    gives: Control,
    settings: {
        shape: Choice(Shape) = Shape::Sine, "The shape of each cycle.";
        cycle: Beats(0.0625..64.0) = 4.0, "How long one cycle lasts.";
        start: Percent(0.0..100.0) = 0.0, "How far into the cycle it begins.";
    }
}

/// What it remembers between blocks.
struct State<const V: usize> {
    phase: Wide<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings = Settings<V>;

    fn new(_: SampleRate) -> Self {
        State { phase: Wide::ZERO }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        // Normally carry on from where it was, so changing `cycle` never makes it jump.
        // After a start or a jump, work it out from the beat, so it lines up with the music.
        let cycle = set.cycle.end();
        let carry_on = self.phase + io.beats / cycle;
        let line_up = io.age / cycle;
        self.phase = io.started.pick(line_up, carry_on).fract();

        let x = (self.phase + set.start.end() / 100.0).fract();
        io.control = match set.shape {
            Shape::Sine => (x * TAU).sin(),
            Shape::Triangle => 1.0 - ((x + 0.25).fract() - 0.5).abs() * 4.0,
            Shape::Saw => x * 2.0 - 1.0,
            Shape::Square => x.below(0.5).pick(Wide::ONE, -Wide::ONE),
        };
    }
}

#[test]
fn lines_up_with_the_beat() {
    let lfo = Try::node("lfo").set("cycle", 4.0);
    assert_near(lfo.control_at_beat(1.0), 1.0); // a quarter of the way: the top
    assert_near(lfo.control_at_beat(3.0), -1.0); // three quarters: the bottom
    assert_near(lfo.jump_to(101.0).control_at_beat(101.0), 1.0); // the same after a jump
}
```

## An effect: the compressor

A sidechain is only this node with another track connected to `trigger`.

```rust
use kit::*;

node! {
    id: "compressor", name: "Compressor",
    about: "Turns the sound down when it, or its trigger, gets loud.",
    takes: [sound, trigger],
    gives: Sound,
    settings: {
        threshold: Db(-60.0..0.0)    = -18.0, "How loud before it acts.";
        ratio:     Ratio(1.0..20.0)  = 4.0,   "How hard it turns down.";
        attack:    Ms(0.1..200.0)    = 10.0,  "How quickly it turns down.";
        release:   Ms(5.0..2000.0)   = 120.0, "How quickly it lets go.";
        makeup:    Db(0.0..24.0)     = 0.0,   "Turns the result back up.";
    }
}

struct State<const V: usize> {
    rate: SampleRate,
    /// How far it's turned down now, in dB.
    cut: Wide<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings = Settings<V>;

    fn new(rate: SampleRate) -> Self {
        State { rate, cut: Wide::ZERO }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let down = self.rate.glide(set.attack.end());
        let up = self.rate.glide(set.release.end());
        for i in 0..BLOCK {
            // With nothing connected to `trigger`, it listens to its own sound.
            let heard = io.trigger.map_or(io.sound[i], |t| t[i]).loudest();
            let over = (heard.to_db() - set.threshold.at(i)).max(0.0);
            let want = over - over / set.ratio.at(i);
            let speed = want.above(self.cut).pick(down, up);
            self.cut = self.cut + (want - self.cut) * speed;
            io.sound[i] = io.sound[i] * (set.makeup.at(i) - self.cut).from_db();
        }
    }
}

#[test]
fn the_trigger_turns_the_sound_down() {
    let quiet = Try::node("compressor").sound(0.05);
    assert_near(quiet.level(), 0.05); // below the threshold: untouched
    let pushed = quiet.trigger(1.0); // 18 dB over, at 4:1
    assert_near(pushed.level(), 0.05 * 10f32.powf(-13.5 / 20.0));
}
```

## What the description gives you

From the `node!` part alone, dawai makes the panel, what `find` tells agents, automation, saving, range checks and most tests. An agent asking about the LFO sees:

```
lfo   gives Control
Moves a setting up and down in a repeating shape.
  shape   Sine, Triangle, Saw, Square   Sine   The shape of each cycle.
  cycle   Beats 0.0625 to 64            4      How long one cycle lasts.
  start   Percent 0 to 100              0      How far into the cycle it begins.
```

## Rules

**The description**
- `id` is saved in songs, so it never changes. `name` can.
- Every setting has a unit, a range, a starting value and one plain line of help.
- **Numbers are always in the real unit.** 4 beats is 4 in the file, in the song, on the panel and to an agent. Nothing is secretly 0 to 1.
- A choice, such as a shape, can be set but not added to.

**The code**
- `State` holds what the node remembers. `run` handles one block of 32 samples.
- **`Wide` is one number for each voice.** Write the maths once and it works for one voice or eight. The patch decides whether a node runs for each voice or once for the whole instrument, so the file doesn't mention it.
- `set.cycle.end()` is a setting's value at the end of the block. `set.ratio.at(i)` is its value at one sample, sliding smoothly. Controls use the first, sound uses the second.
- Automation, LFOs and macros are already included in those values. A node never knows what's moving it.
- **A control gives a number from −1 to 1.** How far that moves something is set on the connection, for example "+7 semitones".
- `io.started` marks voices that begin in this block. `io.age` is how many beats since the note began, or the position in the song for a whole instrument.
- `io.trigger` is empty when nothing is connected. The node decides what to do then.

**Not allowed**
- Using anything outside the kit, including other nodes. If two nodes need the same maths, it goes in the kit.
- Reserving memory, waiting, or reading files in `run`.
- Knowing about tracks, clips, agents or the app.

**Tests.** The shared rules already check that every setting matters, levels are sane, and edits elsewhere aren't heard. Add one or two tests for what makes this node itself.

## Not shown yet

These need the real engine first. The chief architect adds an example of each to this page as it's settled:
- a node that plays notes, or plays samples
- a setting that can be moved at full audio rate, such as filter cutoff
- a node that delays the sound, such as a limiter
- a hand-made panel
