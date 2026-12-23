Instruments lead: a reverb, from a small room to a huge hall.

**Done when**
- `room` takes a sound and runs once, with these settings:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `size` | Percent, 0 to 100 | 50 | How big the room is. Small is tight, large is a hall |
| `decay` | Ms, 100 to 20000 | 1800 | How long it takes to fade by 60 dB |
| `tone` | Hz, 500 to 20000 | 6000 | Sounds above this fade sooner, so it gets duller as it goes |
| `wait` | Ms, 0.1 to 500 | 10 | How long the sound waits before it goes into the room. The first echo comes a little later: 12 ms in a small room, 61 in a large one |
| `mix` | Percent, 0 to 100 | 30 | How much of the room is heard, against the sound as it came |

- The starting values are a first guess that nobody has listened to. Change one if your ears say so, and say why in the pull request.
- It's wide from a sound that's the same on both sides, and it never grows.
- With `mix` at 0 the sound comes out exactly as it came in, and it's never late.
- **Turning `size` never bends what's ringing.** Each line fades from its old length to its new one, and the lines take turns: one every 25 ms, over about 10 ms, in a straight line, to where `size` is at that moment. So a jump has arrived after 0.2 s, and a slow turn glides. Sliding the lengths is out: from one end to the other it bends what rings by 28 semitones.
- **Below `tone`, the room by itself is as loud as the sound that came,** within 2 dB, at any `size` and `decay`. `mix` goes between the two at equal power, so turning it doesn't change how loud it is altogether. At 30 the sound is 1 dB down, and the room is 7 dB below what came.

**Its own tests**
- `decay` is as long as it says, at a short, a middle and a long setting, at a small and a large `size`, and at 96,000 samples a second. Measure it well below `tone`. For a long one, time the first 20 dB and multiply by three: that's enough, and quicker.
- No single pitch rings on above the rest. Say how you measured it.
- Moving `size` and `wait` while it plays doesn't click, cut or run away. Also with `size` going up and down for ten seconds at the longest `decay`: moving the distances is what could make it grow. Each second is quieter than the last.
- A tone that rings while `size` jumps from 100 to 0 keeps its pitch: the middle of all that's left stays within 15 Hz of 440.
- With `mix` at 100, a sound below `tone` comes out as loud as it went in, at short and long decays and at both ends of `size`.
- The same sound on both sides comes out different on each, and about as loud.

**Must stay true**
- One new file in `crates/nodes/src/all/`. Nothing else is edited but one line of a test, which lists everything that can be added: the answer to `reverb` in `crates/dawai/tests/edits.rs`. Put the new id there under Effects, in the order of the alphabet. The node uses only the kit.
- `run` reserves no memory, waits for nothing and adds up no beats of its own.
- **A tempo glide doesn't touch it:** it counts in ms. Turning `size` or `wait` while it rings makes no click and no cut.
- Starting values and ids are chosen with care: once dawai can save songs (#326), they can never change. List every id, unit, range and starting value in the pull request, as #264 did.
- `./check full` stays within its limit.

**Rough approach:** eight or so `Line`s of lengths that share no common beat, each fed from all the others by a mix that adds no loudness, with a `Filter` in each. Work the lengths out in ms from the rate, never as a number of samples: a shared rule compares it at 48,000 and 96,000. Each line is turned down by its own length against `decay`, so that all of them fade together. The filters can share one `Edge`, at 0.707. `line.between` reads between samples, so a length can sway a little. Hear each line before it's turned down for `decay`: then a short `decay` in a large room isn't silent, and nothing loud is stored that could burst out when `decay` is turned up. Try two layouts and say why you kept one. It's the node where listening matters most.

**Checks that prove it:** the shared rules in `every_node.rs`, plus the tests above. Break the node once in each way they guard against, see them fail, and say in the pull request what you broke. Also say what it costs to run, and render a short WAV with `cargo run --release -p nodes --example hear`, which prints the cost too. Say in the pull request how to make it again, so anyone can listen.

**If the kit is missing something,** don't work around it. Tell the instruments lead, who takes it to the core.

**Something to listen to:** the short tune `hear` plays through every effect, dry (`mix=0`), in a small room and in a hall, and with `size` turned from 100 to 0 over two seconds and back. (`hear` can't turn a setting: that one needs the throwaway program below.) It writes over its file each time, so copy each one away. That tune has no drum. A single hit shows ringing best, so make one with a small throwaway program that isn't committed.

**Known, and accepted:**
- Each fade costs a little of what rings, up to 1 dB in the smallest room. So while `size` keeps moving, a very long tail fades sooner: up to about 5 dB a second more. Once `size` rests, `decay` is right again.
- The first echo is 12 to 61 ms late even with `wait` at its shortest. Letting some sound straight through would colour it.

**Needs:** nothing more: all of #70 is in main.

Checked against main at 647d6ab. plan/node-files.md wins where they differ.

Part of #2.
