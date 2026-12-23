Instruments lead: an echo in time with the song, for dub chords and for space around a tune.

**The owner's wish, 23 December 2026:** "when you change the delays time and you get nice smooth changes not crackles and cuts", also while the tempo moves with echoes ringing. So this doesn't merge if turning `time` or moving the tempo clicks or cuts.

**Read first:** plan/node-files.md, crates/nodes/AGENTS.md, and what this is made from:
- `Passed` in the kit, which counts back in beats (#430), and `echo_by_the_beat` in `crates/nodes/tests/rules_notice.rs`: a whole echo in 20 lines. This is that one with more to it.
- `crates/nodes/src/all/stutter.rs`: it runs once, and keeps what's the same for every voice as plain numbers, from voice 0.
- `crates/nodes/src/all/delay.rs` (#497): how feedback may howl and always comes back. Copy that from there. Its `tone` also does nothing at the top.

**Done when**
- `echo`, named "Echo", takes a sound, gives a sound, has `runs: Once`, and these settings:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `time` | Beats, 0.03125 to 4, `fast` | 0.75 | How long after the sound each repeat comes. |
| `feedback` | Percent, 0 to 120 | 50 | How much of each repeat comes back in the next. At 100 % they go on and on, and over 100 % they grow until it howls. |
| `tone` | Hz, 200 to 20000 | 5000 | Takes the highs off, so each repeat is duller than the last. At the top it does nothing. |
| `sides` | Percent, 0 to 100 | 0 | How far repeats go to the side: the first to the left, the next to the right, and so on. |
| `motion` | Choice: Slide, Fade | Slide | What happens when the time is turned. Slide bends the pitch, as tape does. Fade keeps it. When the tempo moves, both bend a little, to stay on the beat. |
| `mix` | Percent, 0 to 100 | 30 | How much of the echo is heard, against the sound as it came. |

- About, for `find` and the panel: "A delay in time with the song: the sound comes back again and again."
- **Every repeat comes exactly `time` beats after what it repeats,** also while the tempo glides or steps.
- **It may grow and howl, in time with the song, and nothing turns it down or warns about it.** The owner wants that to be possible ("you might want this"). Turn `feedback` down, and it comes back. The help says what happens as a plain fact.
- It rings on after the sound stops, and when the song jumps or stops.

**What it remembers:** a `Passed` with room for 4 beats, two `Line`s that are `passed.longest()` long, two `Filter`s, the low cut's memory for each line and side, and these plain numbers:
- `now`: how many beats back it plays. In the first block it's `time` at once.
- `next`: with Fade, where it's going, if it's on its way. `turned`: how far it has come, from 0 to 1.
- `waited`: how many beats since the last fade began. It starts high.

**What `run` does**

Once a block: `passed.next(io)`. Then `each`, how many beats a sample lasts: `now` divided by how many samples ago `passed.ago(now, 0)` says that was. (`io.song.each` is 0 while the song stands still, so don't use that.)

At every sample:
1. **Where to play from.** `waited += each`. Then:
   - **On its way** (`next` is set): `turned` goes up by one over the samples in 40 ms. At 1, `now` is `next`, and `next` is empty. This comes first, whatever `motion` says.
   - **Slide:** `now += each * ((time - now) * 8.0)`, where the part in the outer brackets is kept from -1/3 to 1/3. Within a millionth of `time`, it's `time`. That's what keeps the bend to a fifth down or a fourth up.
   - **Fade:** if `time` is more than 0.00001 from `now`, and `waited` is more than `now` or 1 beat, whichever is less: `next` is `time`, and `turned` and `waited` are 0. That wait keeps a `time` that moves all the time from fluttering.
2. **Read both lines,** before anything goes in: `line.back(...)` at `passed.ago(now, i)` with one taken off `whole`, because the newest in the line is still the sample before. On its way, read at `next` too, and go from one to the other by `turned * turned * (3 - 2 * turned)`.
3. **Take the highs off both:** `low` of its filter, at `tone` with a peak of the square root of a half. From 16,000 to 20,000 Hz blend that away, as delay.rs does. Call the results `odd` and `even`.
4. **What goes round, as in Delay,** for `odd` and for `even`: its low cut at 5 Hz, times `feedback / 100`, times 0.9999, then the limit, and exactly 0 once it's under 1e-9. What isn't a number is taken as 0. **Only the limit is a little different,** because the repeats are in two lines and together they must be no louder than Delay's one. On each side, `m = ((odd.abs() + even.abs()) / 4.0).max(1.0)`, and both are multiplied by `(2.0 - 1.0 / m) / m`. That's Delay's own curve: up to 12 dB over full level it changes nothing, and it never gets past 18.
5. **Put in:** the first line gets what came in, as it came, plus that `even`. The second gets that `odd`. So the first, third and fifth repeats are in one line and the others in the other, and that's how they can go to different sides.
6. **To the sides:** with `s = sides / 100`, a sound that goes left gives `left * (1 - s) + (left + right) * s * 0.7071` on the left and `right * (1 - s)` on the right. `odd` goes left, and `even` goes right in the same way, mirrored. Add them up: that's the echo.
7. **Out:** what came in times the cosine, plus the echo times the sine, of `mix / 400` of a turn: `(0.25 - m).sin_turn()` and `m.sin_turn()`.

It's never in a Notes box, so `clear` only has to clear the lines, the filters and the low cuts.

**Its own tests.** The first two and the last two matter most.
- **On its beat:** a click, `mix` at 100, `feedback` at 50, `tone` at the top. At 120 beats a minute repeats come at samples 18,000, 36,000 and 54,000 after it, each half as loud. Then at 126, with `.bpm_to` down to 96 from beat 4 to 8, and again in one step at beat 4: a click at beat 3.6 comes back at 4.35, 5.1 and 5.85, within 1 ms.
- **No click and no cut:** a 60 Hz tone at half of full level, with `mix` at 100. `time` goes from 0.75 to 0.3 and back with Slide and with Fade, and the tempo steps and glides by 30. No sample is more than 0.02 from the last. With noise instead of the tone, and `time` moved up and down once a beat by a cable, no 50 ms are silent.
- **Slide bends, Fade doesn't:** a 500 Hz tone, `feedback` at 0, `mix` at 100, `time` from 0.25 to 1 at beat 4. With Slide it's 333 Hz from beat 4.5 to 6, and 500 again after beat 7. The other way it's 667 for a while. With Fade it's 500 from beat 4.2 on.
- **Sides:** with `sides` at 100, a click's first repeat is only on the left and its second only on the right.
- **As loud as what came in:** at the starting values, noise comes out within 1.5 dB of how it went in, from beat 4 to 8.
- **A howl, and back,** as Delay's own test: `feedback` at 120, `mix` and `sides` at 100, and noise for a second, with `time` at 0.03125 and at 0.25. For ten seconds it stays under 13 and doesn't go silent. The same with `sides` at 0 stays under 9. Then `feedback` goes to 50 and the noise stops. Five seconds later it's under a thousandth, and a click sounds as it does in a new Echo.
- **It can't stick,** as Delay's own test: a steady 1 for a second with `feedback` at 120 and `time` at 0.03125, then nothing, with `feedback` at 90. Two seconds later it's under a thousandth.

**Must stay true**
- One new file, `crates/nodes/src/all/echo.rs`. Nothing else is edited but one line of a test, which lists everything that can be added: the answer to `reverb` in `crates/dawai/tests/edits.rs`. Put `echo` there under Effects, in the order of the alphabet. The node uses only the kit.
- `run` reserves no memory, waits for nothing and adds up no beats of its own.
- **One line in `delay.rs` changes too.** An agent that searches for "delay" gets the node of that name and nothing else, and what it wants is often this one. So Delay's own line ends in: "For repeats in time with the song, use Echo."
- List every id, unit, range and starting value in the pull request. Once the owner has a copy of dawai with this in it, they can never change.
- What's far back stays there: nothing that rings is thrown away when `time` or the tempo moves.

**Checks**
- `NODE=echo cargo test -p nodes --lib -- echo:: every_node::`, then `./check quick`. The reviewer runs the full check, in its merging turn.
- No planted faults, and no more tests than these: the shared rules do the rest.
- What it costs: `cargo run --release -p nodes --example hear -- echo`, with Slide, and with Fade.
- **Something to listen to:** one WAV made with `Try`, five parts of 12 seconds, with a list in the pull request of what begins at which second. A short, dull saw chord comes in at the start of each, with `feedback` at 80 and `sides` at 60: the tempo from 126 to 96 over 4 beats while it rings, then over 32. Then, at a steady tempo with a chord every two beats, `time` goes from 0.75 to 0.5 and later to 1, with Slide, and the same with Fade. Last, one chord with `feedback` at 115 for eight seconds and then at 40. Turn the whole recording down by 18 dB, so that the howl isn't cut off in the file, and say so. `git show origin/sounds/noise:crates/nodes/examples/noise_recording.rs` is a program to copy from. Put yours and the WAV on a branch of their own, `sounds/echo`, which is never merged. Say plainly that nobody has listened yet.

**Memory:** two lines of 12 seconds, four beats at the slowest tempo. That's about 9 MB at 48,000 samples a second. Say in the pull request what it is.

**Known, and not to solve here:** a render of the whole song ends after 2 quiet seconds (`crates/dawai/src/render/ends.rs`), so it can end between two repeats that are further apart than that, such as 4 beats at under 120 a minute. #538 sees to that, and this doesn't wait for it.

**What a moving tempo does to the pitch,** worked out for `time` at 0.75, from 126 down to 96: the first repeat goes 79 to 99 cents down when it takes a bar, 10 to 13 when it takes eight. Later repeats bend more, and never more than 471, which is the two tempos against each other.

**If something here turns out wrong,** trust what you measure, say so in the pull request, and tell architect-3 if it changes a setting. If the kit is missing something, don't work around it: tell the instruments lead.

**Needs,** all in main: Delay (#497), for what goes round. #430's counting and `.bpm_to`. #496, whose shared rules try a choice such as `motion` while something else moves. **Builder:** sonnet.

Checked against main at 5a16033, by reading. Nothing was run. This text is newer than any comment below, and plan/node-files.md wins where they differ.

Part of #2.
