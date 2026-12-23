Instruments architect: the facts for "what can't dawai make yet", compared with a well-filled modular synth. By reading and thinking only, main at 38c1feb1. Nothing was built, run or listened to. **"Guess" marks what isn't from the code.** Nodes are in `crates/nodes/src/all/`, one file each.

**In short**
- As a patch bay, dawai is further than it looks: any wiring without a loop works, inside a note too, and sound can move seven settings at full speed.
- **Three things are missing that a modular leans on:** multiplying two sounds, loops, and controls that come from sound or hold a value. The first and the third fit the plan as it is. **Loops don't: plan/architecture.md says "Loops are refused",** and the ideas in there are the owner's to change.
- The first and the third are mostly small nodes, one file each. Loops need work in the core.

# 1. The table

| Kind | In main | Has a ticket | Neither | What that keeps you from |
|---|---|---|---|---|
| **Sources** | Saw, Noise (white, pink, crackle), Kick, Sampler, Grains | Tone: sine, triangle, square with a moving width (#398). Thicker saw (#126), FM pair (#297), Metal noise (#481), Pluck (#128) | A wave you draw, or a row of waves to move through. A tone started again by another (sync). A tone at a fixed pitch | Glassy, shifting digital pads. The tearing sync lead. Fixed pitch and sync may be had with Touch and Tone's `phase` (guess) |
| **Filters** | Filter: low, band, high, 12 dB an octave, a peak of up to 24 dB. Two in a row make 24 dB an octave | EQ (#299), Phaser (#122) | One that sings by itself. One that gets dirty inside. A comb. A resonator that rings for seconds | Whistling and acid filters, struck wood, glass and bells made from a click. At full resonance a click at 200 Hz dies in about 0.2 s (sum) |
| **Shapers** | None | Drive: soft, hard, fold, crush (#400), over clipping (#399) | A curve you draw. Bits and sample rate apart | Little. Drive covers most of it |
| **Envelopes and other controls** | Envelope, only started by a note. LFO in beats, Free LFO in Hz, Macro | Touch: how hard, how high, random for each note (#125) | **One that follows how loud a sound is.** An envelope started by another sound. One that goes round. More than four stages. A drawn LFO. A lag | Auto-wah, a pad that opens with the drums, a talking synth (vocoder), one part shaping another |
| **Clocks and sequencing** | Notes and clips. The engine plays automation curves. LFOs from 1/64 of a bar to 16 bars | Players: code that makes notes and values on each loop (#140, #142). Note tools (#146, #147). Agents writing automation (#102) | A clock or a step row as a part of the patch | Little for music in time. You can't have a patch that plays itself without a player |
| **Mixing and routing** | Any number of cables from and to a node, side by side chains, Level with pan, sends, triggers from any track | Solo (#174), making sends by hand (#180) | **Loops. Turning a sound upside down,** so taking one from another. Left and right apart, or middle and sides | Phase tricks, widening, "only what the filter took away", everything in part 2 |
| **Time and space** | Stutter | Echo (#296), Room (#298), Chorus (#127), Stretch (21 in the list on #2) | **A plain delay in ms that anything can move.** A pitch shifter, a frequency shifter, a freeze | Combs, tape wobble at any speed, metal pipes, rising echoes (shimmer), the endless barber pole |
| **Random** | Noise, and every note's own `luck` inside nodes | Touch (#125), players | A new random value on every step or beat, or one that drifts slowly | The classic bubbling random filter. Slow, living drift that never repeats |
| **Logic** | Gate opens for a sound | None | Compare, and, or, divide. Anything that makes a note from a sound | Drums that set off other parts. Players can do some of it for notes, once for each loop and without hearing anything |
| **Sound from outside** | Files can be read (`crates/sound-files`), but not brought in | Importing (#486). Recording some of the song's own bars (#390) | A microphone or line in. plan/product.md says "possible later" | Playing your voice or a guitar through a patch |

Agents can't write automation yet, as far as I can see in `crates/tools/src/edit`.

# 2. Sound that feeds back into itself

**Main refuses every loop of cables,** through sound, triggers and controls together, inside a Notes box and between tracks.
- The song: `crates/song/src/rules/loops.rs`, "this would feed back into itself". plan/song-format.md says a box counts as one thing in this.
- The engine: `crates/engine/src/order.rs`, and "the cables go round in a loop" in `crates/engine/src/wiring.rs`.

**Why:** plan/architecture.md says so, as an idea of the owner's. And the engine runs each node once in every block of 32 samples (`BLOCK` in `crates/kit/src/wide.rs`), each after everything it needs. In a loop there's no such order. A loop with nothing late in it can't be worked out at all in this way. The rule also means nothing can run away.

**What feeds back already** does it inside one node: the filter's ring in main, and Echo, Chorus, Phaser, Pluck and Room as tickets. So dub echoes come. What doesn't come is putting *your own* filter, drive or pitch into the loop.

**What a loop needs: one node that breaks it.** I'd not allow loops everywhere. I'd make a Delay node, useful by itself, and a loop is allowed only if it goes through one. chief-architect-1 says the same. It gives what came in at least one block ago, so the order stands again.
- **The shortest time is 32 samples:** 0.67 ms at 48,000 a second, 0.73 at 44,100. So a Delay from 1 ms up is the same at every rate. That means tuned loops up to about 1,000 Hz. Higher strings have to stay inside one node, as Pluck does. So does a tone that shapes itself, because that needs a loop of one sample.
- **In the song:** the list of nodes says which node breaks loops, and the rule leaves out cables into it. The song file gets no new kind of thing.
- **In the engine:** leave the same cables out of the order and of the sums that keep late sound in time. Read what's kept from the block before: `Kept` in `crates/engine/src/kept.rs` can do that already. Nodes in the loop that are late by themselves, such as a Limiter, make it that much longer, and the reply says so.
- **When a playing song is edited,** a loop has to go on through the change, and a closed one has to fade. The engine already cuts an old cable when an edit would make a loop for a moment (`order_all` in wiring.rs). **This is the part I'm least sure of,** so whoever builds the loop starts with a small trial of it: an edit in the middle of a loop that rings.
- **In a Notes box** each note has its own loop. That's what makes strings and pipes of it, and what costs memory: 64 voices of half a second at 48,000 take 12 MB (sum). So inside a box it has to be short.

**What can go wrong**

| | What I'd do |
|---|---|
| **The level runs away.** Today a node over 120 dB is switched off (`is_sound` in `crates/engine/src/round.rs`), but a level just below that has gone out by then | A soft ceiling at full level, right where the loop closes. A Delay in no loop leaves the sound as it came, however loud. Every loop goes through one, so none can grow past it. More than 100 % then howls at a steady level, as on a real one. The song's own limiter comes after |
| It drifts to one side of zero | A very low cut in the same place |
| **It never ends,** and a render waits for silence | A render of the whole song already stops 30 s after the last clip (being built, #105). Below 100 % it should always die away. At 100 % it may go on, but never grow |
| It doesn't sound the same from every place in the song | It can't. `hear` runs in from about 4 s before, which is too short for a long loop. It has to say so |
| A dead tail makes the processor slow | #447 measures that already |
| Someone makes one by mistake | Loops stay refused without a Delay, and the refusal says so |

**What it costs to build:** two pull requests by the chief architect's count, the Delay and then the loop, and the loop not before #97's last part. **What it costs to run:** about as much as a filter and a half for each voice (guess). A song without one pays nothing.

# 3. One sound moving another at full speed

**Yes, at every sample, into settings marked `fast`.** A sound into any other setting is refused (`crates/song/src/rules/boxes.rs`, and again in `ready.rs`). An envelope is fast too. The LFOs and the macro give one value for each 32 samples, with a straight line in between.

**All seven in main**

| Node | Fast |
|---|---|
| Saw | `tune`, `level` |
| Sampler | `tune`, `level` |
| Filter | `cutoff` |
| Noise | `level` |
| Kick | `level` |

**In tickets:** Tone's `tune`, `width`, `phase` and `level`, FM pair's `tune`, Phaser's `centre`, Metal noise's `level`.

**Ought to be, and isn't**

| | Why |
|---|---|
| **Level's `level` and `pan`** | It's the only way to move the loudness of a finished sound, or of several together. Today only the sources can be moved |
| **Kick's `tune`** | Rough, growling and metallic drums |
| **Filter's `resonance`** | A sound opening and closing the ring |
| **Drive's `amount`** (#400) | Before it's built is the cheapest moment |
| FM pair's `bite` (#297) | The same |

Not worth it: times, Compressor, Gate, Limiter, Stutter, Room. Grains' `place` only counts when a piece begins.

It's little work. Level, Kick, Filter and Grains already use these at every sample (`.at(i)`), so it's one word in each file, and a test. What it costs to run has to be measured. `fast` can also be added later without harming a song (plan/node-files.md).

**Inside a Notes box** (`crates/engine/src/notes_box/each.rs`)
- **From inside to inside:** each note has its own. A tone moves the filter of its own note only.
- **From outside into a box:** it works, and every note gets the same. It can be up to 0.7 ms late for a note that's sounding (plan/node-files.md). So for FM the two tones belong in one box.
- **From inside to outside:** a control can, and follows the newest note. A sound can't: it only leaves through the box, all notes added up (`boxes.rs`).
- A control inside can't move its own box's settings, such as `release` (`loops.rs`).
- A stereo sound moves a setting by the middle of its two sides (`at` in `crates/engine/src/out.rs`).

# 4. The other rules that limit

| Rule | How it is | What it costs |
|---|---|---|
| **Amounts are only in the setting's unit** | True (`crates/kit/src/describe/units.rs`). Pitch in semitones, loudness in dB, times by doubling | Good for people. But strong FM into `tune` goes out of tune: that's why Tone has `phase`. And loudness moved in dB never goes through zero, so it isn't multiplying. Lowering the rule isn't needed, only nodes where it matters |
| **Can an amount be moved?** | Not the cable's own: it's fixed (plan/song-format.md). But an LFO's and an envelope's `depth` can, and so can a tone's `level`, or a Level between a sound and what it moves. An LFO's `depth` counts for everything it's connected to | Little. For one target alone you add a second LFO. `depth` can't go below 0, so nothing turns over |
| **Multiplying two sounds** | **No.** Nothing in main or in a ticket | Ring modulation: bells, robots, clangs. Clean tremolo at full speed. Turning a sound upside down |
| **A control from how loud a sound is** | **No.** Compressor and Gate work it out, and keep it to themselves. A sound connected to a setting gives its wave, not its loudness | See "Envelopes" in the table |
| **A value held until the next note** | No, except `luck` inside a node. Touch (#125) brings how hard, how high, and random. Nothing holds an LFO or a sound | Stepped random, and patterns that change once a beat |
| **A control can't go into an input** | True, only into settings (`boxes.rs`) | Nothing, if a node has a fast `value` to take it |
| **Envelopes only in a box** | An agent is refused one on a track (`crates/tools/src/edit/add.rs`). One inside may move something outside | Little |

# 5. My ranking

**1. Multiply. The most for the least.** One node, one file: a sound times a number from -100 to 100 %. The number is `fast`, so another sound can be it, or an LFO or an envelope. Set it to 0 and move it by 100 % with a second sound, and that's a ring modulator. At -100 % the sound is upside down.
- I first thought of the second sound as a `trigger`. The chief architect's way, as a setting, is better, because controls can move it too. It uses the middle of the second sound's two sides, which hardly matters.
- The kit, the engine and the song need nothing new.
- With it I'd make `fast` what part 3 lists, in the same week.
- **Size: small.** One pull request for the node, one for the `fast` ones. Sonnet.

**2. The Delay, and then the loop through it. The most new sound of all.** The Delay by itself is one node file: from 1 ms, `fast`, also inside a Notes box, and it can follow the note. That's combs, flangers and tape wobble. The loop then gives pipes and strings from parts, howls, drones that change by themselves, and echoes that get dirtier or higher each time round. It multiplies the worth of every other node, because each can go in the loop.
- **Size: the Delay is small to medium. The loop is large,** opus, in the song and the engine, after #97's last part. It needs the owner's yes, because it changes an idea.

**3. Follow and Hold, close behind.** Two controls, one file each, sonnet.
- **Follow:** how loud a sound is, with a rise and a fall time. With filters it makes a vocoder too.
- **Hold:** takes a value and keeps it until the next note, beat or hit, and can slide between them. With noise into it, that's stepped random. With a long slide, drift.
- An envelope that a hit can start is one more input on Envelope. An input can always be added later.

**The order I'd build:** Multiply and the `fast` ones, Touch (its ticket is ready), Delay, Follow, Hold, and the loop as soon as #97 is done and there's a yes. All after Tone and Drive.

**What I'd leave for later:** drawn waves and moving through them, a pitch shifter, a frequency shifter, a ringing resonator. Each is a good node of its own and opens one kind of sound. A microphone is the owner's to decide: plan/product.md puts it later.

**Least sure:** how much work the loop is when a playing song is edited, whether a shared test in `every_node.rs` minds a control that listens to a sound, and how good any of this sounds.

# 6. Where this differs from chief-architect-1's part

We agree on what's true today, on Multiply first, and on Delay with the loop as the largest gain. Small differences:
- **Tone adds four `fast` settings, not five:** `tune`, `width`, `phase` and `level`. `wave` is a choice, so it can't be.
- **Touch:** they rank it second. I leave it out of the ranking, because it has a ticket and is already next on our list after Room.
- **Hold is only in mine:** a value kept until the next beat or hit. Touch gives a random number for each note, but nothing for a note that's held, or for an effect on a whole track.
- **They ask for a yes from the owner before loops.** I'd missed that line in plan/architecture.md. They're right.
