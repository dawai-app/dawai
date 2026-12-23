Instruments lead: an EQ, to give each part its own place from low to high.

**Read first:** plan/node-files.md, crates/nodes/AGENTS.md, `crates/kit/src/sound/filter.rs`, and the node to copy from: `crates/nodes/src/all/filter.rs`. This one is five of those in a row.

**Done when**
- `eq`, named "EQ", takes a sound and gives a sound, in a Notes box or outside one, with these settings:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `low_cut` | Hz, 20 to 1000 | 20 | Takes away what's below this. At 20 Hz it does nothing. |
| `low` | Db, -15 to 15 | 0 | Turns the lows up or down: everything below low_at. |
| `low_at` | Hz, 20 to 1000 | 100 | Where the lows end. Right there it's half as many dB. |
| `low_mid` | Db, -15 to 15 | 0 | Turns up or down what's around low_mid_at. |
| `low_mid_at` | Hz, 20 to 20000 | 400 | The middle of what low_mid moves. |
| `low_mid_width` | Semitones, 1 to 48 | 12 | How wide that is, from where it's half as many dB on one side to the other. 12 is an octave. |
| `high_mid` | Db, -15 to 15 | 0 | Turns up or down what's around high_mid_at. |
| `high_mid_at` | Hz, 20 to 20000 | 2500 | The middle of what high_mid moves. |
| `high_mid_width` | Semitones, 1 to 48 | 12 | How wide that is, from where it's half as many dB on one side to the other. 12 is an octave. |
| `high` | Db, -15 to 15 | 0 | Turns the highs up or down: everything above high_at. |
| `high_at` | Hz, 1000 to 20000 | 8000 | Where the highs begin. Right there it's half as many dB. |

- About, for `find` and the panel: "Turns parts of a sound up or down, from low to high. A new one changes nothing."
- **A new one gives exactly what came in,** to the last digit.
- **A cut undoes the same boost.**
- `test_with: { low: 6.0, low_mid: 6.0, high_mid: 6.0, high: 6.0 }`, or the other settings do nothing in the shared tests. `Try::node("eq")` starts like that too, so set all four back to 0 in your own tests.

**How: the low cut, and then the four bands, one after the other**

Each has a `Filter` of its own. `FLAT` is the square root of a half.
- **Low cut:** `edge` at `low_cut` with a peak of `FLAT`. `cut` is `(low_cut - 20) / 5`, at most 1. What goes on is `x + (high - x) * cut`, so at 20 Hz it's exactly `x`.
- **Each band** adds some of what its filter gives to the sound, which is nothing at 0 dB:

```rust
/// One band at one sample: where it splits, and how much of the middle and of the end is added.
struct Band<const V: usize> {
    edge: Edge<V>,
    middle: Wide<V>,
    end: Wide<V>,
}

/// Around a pitch.
fn bell<const V: usize>(rate: SampleRate, hz: Wide<V>, db: Wide<V>, width: Wide<V>) -> Band<V> {
    let half = (width / 24.0).pow2();
    let peak = (db * 0.5).from_db() / (half - 1.0 / half);
    Band {
        edge: Edge::new(rate, hz, peak),
        middle: (db.from_db() - 1.0) / peak,
        end: Wide::ZERO,
    }
}

/// Everything to one side of a pitch. `side` is -0.25 for the lows and 0.25 for the highs: that moves the edge so that
/// it's half as many dB at `hz`, and a cut undoes a boost.
fn shelf<const V: usize>(rate: SampleRate, hz: Wide<V>, db: Wide<V>, side: f32) -> Band<V> {
    let turn = TAU / 2.0 / rate.0;
    let edge = ((hz * turn).map(f32::tan) * (db * side).from_db()).map(f32::atan) / turn;
    Band {
        edge: Edge::new(rate, edge, Wide::all(FLAT)),
        middle: ((db * 0.5).from_db() - 1.0) / FLAT,
        end: db.from_db() - 1.0,
    }
}
```

  With `bands = filter.next(x, &band.edge)`, a bell gives `x + bands.band * band.middle`. The lows give `x + bands.band * band.middle + bands.low * band.end`, and the highs the same with `bands.high`.
- **When something moves, work the band out at every sample,** with `.at(i)`, or it clicks. **When it stands still, once a block:** `x.at(0) == x.end()` says so for each of a band's settings. Every track may have an EQ, so this matters.
- All five filters always run, also at 0 dB, so that turning one up starts from what's playing.
- `clear` clears all five.

**Its own tests**
- **A new one changes nothing:** with all four at 0, both sides come out exactly as they went in.
- **Each band does what it says:** with one band at 12 dB and the rest at 0, a tone at its Hz is 12 dB up for the two middle ones and 6 for the lows and the highs, within 0.1. Half its width to either side, a middle one is 6 up. Five octaves away on the side that isn't meant, nothing changes, within 0.1. `gain` in filter.rs measures this. The highs at 96,000 samples a second too.
- **A cut undoes a boost:** noise through one with every band at 10 dB, and what comes out through another with every band at -10, is the noise again within a thousandth. Give the first one's sound to the second with `.wave(move |t| heard[(t * 48_000.0).round() as usize])`.
- **Low cut:** at 200, a tone at 200 Hz is 3 dB down and one at 50 about 24.
- **No click:** a 50 Hz tone at a quarter of full level, with `low` going from 0 to 12 and then `low_cut` from 20 to 200 while it plays. No sample is more than 0.012 from the last. multiply.rs has such a test.

**Must stay true**
- One new file, `crates/nodes/src/all/eq.rs`. Nothing else is edited but one line of a test, which lists everything that can be added: the answer to `reverb` in `crates/dawai/tests/edits.rs`. Put `eq` there under Effects, in the order of the alphabet. The node uses only the kit.
- `run` reserves no memory, waits for nothing and adds up no beats of its own.
- List every id, unit, range and starting value in the pull request. Once the owner has a copy of dawai with this in it, they can never change.

**Checks**
- `NODE=eq cargo test -p nodes --lib -- eq:: every_node::`, then `./check quick`. The reviewer runs the full check, in its merging turn.
- No planted faults, and no more tests than these: the shared rules do the rest.
- What it costs, standing still and with `low_mid_at` turned: `cargo run --release -p nodes --example hear -- eq low_cut=80 low_mid=-6 high=6` prints the first. For the second, let every band be worked out at every sample once, and don't commit that.
- **Something to listen to:** that command writes a WAV. Make one with no settings given but the four at 0, and one as above. Say how to make them again.
**As loud as what came in:** a new one is, exactly. The first test holds it.

**If something here turns out wrong,** trust what you measure, say so in the pull request, and tell architect-3 if it changes a setting. If the kit is missing something, don't work around it: tell the instruments lead.

**Needs:** nothing. **Builder:** sonnet.

Checked against main at 5a16033, by reading. Nothing was run. This text is newer than any comment below, and plan/node-files.md wins where they differ.

Part of #2.
