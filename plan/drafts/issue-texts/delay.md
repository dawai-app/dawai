Instruments lead: a short delay that anything can move, with its own feedback, that can follow the note. It makes flangers, combs, tape wobble and plucked strings. A fresh agent that was asked for a plucked string gave up on the way it wanted, because this is missing. Later, a loop of cables may go through it.

It's one of the basic parts on [the page](https://github.com/dawai-app/dawai/issues/2#issuecomment-8009721524), which botgod has agreed to. The chief architect has agreed to all of this, in two comments on #394: [the node](https://github.com/dawai-app/dawai/issues/394#issuecomment-8010020484) and [the follow-ups](https://github.com/dawai-app/dawai/issues/394#issuecomment-8010145334).

**Read first:** plan/node-files.md, crates/nodes/AGENTS.md, `crates/kit/src/sound/line.rs` and `recording.rs` beside it, and `crates/nodes/src/all/filter.rs`, the nearest node: an effect with a setting that moves fast.

# 1. In the kit

**A finer way to read between samples: `line.finely(samples)`,** beside `between`, which stays as it is. `between` takes away some of the highs each time, and how much depends on the note. How many dB a second twelve neighbouring notes lose with feedback at 100 %, from the one that loses least to the one that loses most:

| Rate, notes | At | `between` | From 12 samples |
|---|---|---|---|
| 44,100, from C4 | 5,000 Hz | 1 to 24 | 0 to 0.2 |
| | 10,000 Hz | 12 to 351 | 0 to 0.4 |
| 44,100, from C6 | 5,000 Hz | 6 to 81 | 0 to 0.7 |
| | 10,000 Hz | 70 to 1,187 | 0 to 1.2 |
| 48,000, from C4 | 5,000 Hz | 0 to 15 | 0 to 0.2 |
| | 10,000 Hz | 0 to 211 | 0 to 0.4 |
| 48,000, from C6 | 5,000 Hz | 5 to 52 | 0 to 0.9 |
| | 10,000 Hz | 62 to 773 | 0 to 1.6 |

- It works each one out from 12 samples, six to either side, with the curve that `Reader` uses: a Kaiser window on a sinc, here with a steepness of 9. Each set of shares is divided by its sum.
- The shares come from a table with 128 places between two samples, and a straight line between those. `Reader` and this share the code that makes the table, not the table.
- On a whole sample it's exactly that sample. The nearest it can read is 6 samples back.
- **A test holds it:** at every one of the 128 places and halfway between them, for every pitch up to half the sample rate, it's never more than 0.0002 dB louder than what came in. Otherwise a later change to the table would let feedback swell by itself, and nobody would know why. The comment beside the test says so.
- Another test holds the table above, for one pair of neighbours: E4 and F4 at 48,000.

**A mark: `late_on_purpose: true`** in `node!`, after `delays`. It's a promise: whatever its numbers are set to, nothing that comes into the sound input leaves again before 1 ms. **Only following the note, in a Notes box, may make it shorter,** as `follow` does here with high notes, down to 7 samples. (The name is yours to better.)
- For a node with it, `it_is_as_late_as_it_says` asks that instead, with every number at its lowest and at its highest. It tries that outside a Notes box, where no note makes it shorter. `rules_notice.rs` gets a node that has the mark and lets some sound straight through, to see it noticed.
- The loop will rely on it, and #501 sees to the high notes: in a loop, the Delay stays as long as the loop needs. So another node with this mark needs the chief architect's word first, and plan/node-files.md says so. Echo can't have it, because its plain sound goes straight through.

# 2. The node

**Done when**
- `delay`, named "Delay", takes a sound and gives a sound, in a Notes box or outside one, with these settings:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `time` | Ms, 1 to 500, `fast` | 3.82226 | How much later the sound comes. |
| `follow` | Switch | off | In a Notes box, the time follows the note: it's for C4, and halves with each octave up. At 3.82226 ms what rings is in tune with the note. It never gets longer than 500 ms. |
| `feedback` | Percent, -120 to 120 | 50 | How much goes round again. At 100 % sounds in tune with it keep adding up, and over 100 % it howls. Below 0 % it's hollow, and an octave lower. |
| `tone` | Hz, 200 to 20000 | 20000 | Takes the highs off each time it goes round. At the top it does nothing. |

- About, for `find` and the panel: "Gives the sound a moment later, for flangers, combs, tape wobble and tuned ringing. Only the later sound comes out: to hear both, let the plain sound go past it on a second cable." (No recipe for one particular sound in any help text: botgod's rule.)
- **Only the later sound comes out.** The plain sound goes past it on a second cable, which an agent can add in the same edit: `{"connect": "bass/voice", "to": "bass"}`.
- **With `feedback` at 0, what came in goes out exactly, only later,** however loud it is, when `time` is a whole number of samples.
- **Feedback may grow and howl, and nothing turns it down.** The owner wants that to be possible. The help says what happens as a plain fact, not as a warning.
- **It's never broken for good.** Turn the feedback down, and it comes back.
- `takes` is only `[sound]`. If it said `notes`, adding one to a track would put a Notes box round it. In a box the engine tells every node its note anyway. Outside one `follow` changes nothing.

**What `run` does, sample by sample**
1. **How far back:** `n`, which is `time` in samples. With `follow` on, times 2 to the power of `(60 - pitch) / 12`, with the pitch from `io.note.pitch.at(i)`, and the correction below. Never under 7 samples, never over 500 ms.
2. **It gets there by at most half a sample for each sample.** So turning `time` bends the pitch, as tape does, by no more than an octave down or a fifth up, and never clicks. From 10 to 500 ms takes a second. It holds for whatever moves it. A new voice, and a new node, begins right at its own distance. Once it's within half a sample, take the wanted number itself, or rounding keeps it from being exact.
3. **Read, then take in:** `late = line.finely(distance - 1.0)`, before the `push`. The newest in the line is then the sample before this one, which is why it's one less.
4. **What goes round:** `late`, with the low cut, then `tone`, times `feedback`, times 0.9999, then the limit. Push that plus what came in. What comes in isn't cut or bent. What isn't a number is taken as 0.
5. **Out:** `late`.

**The pieces of 4**
- **Low cut:** `low += (x - low) * share`, and `x - low` goes on. The share is `rate.glide` of 31.83 ms, which is 5 Hz. Without it a loop can stick at one fixed value, which is silence for good.
- **`tone`:** the same step with `rate.glide` of `159155 / tone` ms, and `low` goes on. From 16,000 to 20,000 Hz, blend that share up to 1, so at the top nothing is taken.
- **0.9999:** so that at 100 % nothing swells by itself. It's 0.0009 dB down each time.
- **The limit:** up to 4 (+12 dB) nothing changes. Above that, `8 - 16 / x`, and the same with the other sign. It joins on smoothly and never gets past 8 (+18 dB). It's only there so numbers can't run off to infinity, which would make the engine switch the node off for good. A howl settles under it by itself: at 120 % at about +15 dB, with only its tops rounded.
- Once what goes round is under 1e-9, make it exactly 0.

**In tune, with `follow` on.** The low cut and `tone` each move what goes round a little in time, so take that off the distance. Go by the pitch that rings, which comes from `n` and not from the note: they differ as soon as `time` isn't 3.82226. Once a block is enough, sliding to the next.
- `w` is `TAU / n`: how much of a circle it turns in one sample. With `feedback` below 0 it rings an octave lower, so it's half of that. Below 20 Hz, use 20 Hz.
- `lag(a)` is `atan2(a * sin(w), 1 - a * cos(w))`.
- The distance is `n`, minus `lag(1 - tone's share) / w`, plus `((PI - w) / 2 - lag(1 - low cut's share)) / w`.

On paper that's within 1 hundredth of a semitone up to C8, at 44,100, 48,000 and 96,000 samples a second. With `follow` off there's no correction, so the first echo is exactly at `time`.

**The two ends, for the help and the tests**
- Low notes with a long `time` would need more than 500 ms. They stay at 500.
- High notes with a short `time` stop at 7 samples, and notes above that stay flat. At 3.82226 ms every key up to C8 has room. At 1 ms it's from about G6 up, at 44,100. Measure it and put it in the pull request.

**So that a loop can go through it later without changing any song:** the lowest `time` stays 1 ms, in every later version. The engine works in blocks of 32 samples. In a loop, the sound of the block before is added to the line 32 samples back, before the first read, and with this way of reading that needs 38 samples. 1 ms is 44 at the lowest rate. Write that beside the range.

**Its own tests**
- With `feedback` at 50, a click comes out exactly at `time`, at 10 ms, and again at each `time` after that, half as loud each time but for a very little. At 96,000 too.
- With `feedback` at 0, sound comes through exactly: at 60 dB over full level, and at 100 under it.
- **In tune:** `follow` on, `feedback` 99.9, `tone` 8,000, one click in. For A1, A2, A3, A4, A5, C7 and C8, find the strongest pitch near the note: the sound times a sine and times a cosine, each added up, then squared and added, for every hundredth of a semitone from 20 below to 20 above. Within 2. The same for A2 and A4 with `tone` at 1,000, with `time` at 7.64452 (an octave lower), and with `feedback` at -99.9 (an octave lower).
- **Turning `time` never clicks:** a loud 100 Hz tone, `feedback` 0, and `time` from 10 to 500, back, and moved by its whole range three times a second. No step from one sample to the next is over 1.6 times the tone's own largest.
- **A howl, and back:** `feedback` at 120 and noise for a second, `time` at 1, at 20 and at 500. For ten seconds it stays under 9 and doesn't go silent. Then `feedback` goes to 50 and the noise stops. Five seconds later (30 at 500 ms) it's under a thousandth, and after that a click sounds as it does in a new Delay, within a thousandth.
- **It can't stick:** a steady 1 comes in for a second with `feedback` at 120, and then nothing, with `feedback` at 90. Two seconds later it's under a thousandth.
- Both ends from above: it stays at 500 ms, and at 7 samples.
- The correction goes by 20 Hz at the lowest: with `follow` on, `time` at 200 and the note C5, a click comes out about 102 ms later, within half a ms. Going by the 10 Hz that really ring, it would be about 107.
- A note begins with an empty line and at its own distance, also when its voice played another note.

A test that takes half a second or more goes in a longer twin, as checks/AGENTS.md says.

**Memory:** 500 ms, reserved in `new`. At 48,000 samples a second that's 1.5 MB for each eight voices: 4.6 MB for a box of 16, with its spare ones, and 14 MB for 64. Say in the pull request what it is. The range can grow later, never shrink. A new note never empties the line: `clear` forgets it without that.

**Not here:** a time in beats, which is Echo's (#296) and waits for #430. Softer or dirtier feedback: a setting for that can come later, off to begin with. And loops of cables, which have a ticket of their own.

**Something to listen to:** one WAV, with a list in the pull request of what begins at which second:
1. **A plucked string:** 10 ms of noise into it, `follow` on, `feedback` 99, `tone` 6,000. A slow tune of eight notes from A1 to A5. Then the same at -99.
2. The same twelve notes from C6 up, with `tone` at the top. Is one brighter than the next?
3. A flanger: a saw beside itself through the Delay, `feedback` 70, with `time` moved between 1 and 8 ms once in four seconds.
4. Tape wobble: the saw through it only, `feedback` 0, `time` at 20 ms and moved a little, six times a second.
5. One short sound at `time` 300, `feedback` 60, `tone` 3,000.
6. A saw with `time` moved by a tone at 110 Hz.
7. **A howl, and back:** a short drum at `time` 200, `tone` 3,000, with `feedback` at 115 for six seconds, then turned down to 60 while the drum plays again every second.

Nobody has heard a howl from dawai yet, so 7 matters most. Turn the whole recording down by 18 dB, so that the howl is heard and not the clipping of the file, and say so. `git show origin/sounds/noise:crates/nodes/examples/noise_recording.rs` is a program to copy from. Put yours and the WAV on a branch of their own, `sounds/delay`, which is never merged. Say how to make it again, and say plainly that nobody has listened yet.

# For both

**Must stay true**
- `run` reserves no memory, waits for nothing and adds up no beats of its own. The node uses only the kit.
- Nothing else is edited but what's named here and one line of a test, which lists everything that can be added: the answer to `reverb` in `crates/dawai/tests/edits.rs`. `delay` goes in under Effects.
- Starting values and ids are chosen with care: once dawai can save songs (#326), they can never change. List every id, unit, range and starting value in the pull request, as #264 did.
- No node that's in main changes what it plays.

**Checks that prove it**
- `NODE=delay cargo test -p nodes --lib -- delay:: every_node::`, then `./check quick`. The reviewer runs the full check, in its merging turn.
- Break the node and see its tests fail: leave out the correction, the limit, the low cut, and the half sample. Say in the pull request what you broke.
- **What it costs to run:** a sample for each of eight voices, from `cargo run --release -p nodes --example hear -- delay`. And a box with 64 voices held and a Delay in it, its `time` moved by a sound, from a copy of `voices` in `crates/engine/examples/speed.rs` that you don't commit. If the Delay alone takes more than 5 % of a core there, on the Mac, that goes to the chief architect.

**If a number here turns out wrong,** trust what you measure, say so in the pull request, and tell me if it changes a setting. If the kit is missing something else, don't work around it. Tell me, and I take it to the core.

**Needs:** the shared rules that try a node in use (#496), for `follow`. **Yes needed:** the chief architect's. **Builder and reviewer:** opus: the tuning is delicate, and the kit is core. It can be two pull requests, the kit first.

Checked against main at 38c1feb, by reading. The figures are from small sums, not from anything built, and nobody has heard any of it. plan/node-files.md wins where they differ.

Part of #2.
