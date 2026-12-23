Core lead: a sound may go round through a loop of cables, if the loop goes through a Delay. Then every other part can be inside a loop: strings, tubes and metal made from basic parts, howling filters, echoes that get dirtier each time round, sounds that go on by themselves. Written by architect-3, and its shape agreed with the chief architect on #394 ([1](https://github.com/dawai-app/dawai/issues/394#issuecomment-8009857599), [2](https://github.com/dawai-app/dawai/issues/394#issuecomment-8010145334), [3](https://github.com/dawai-app/dawai/issues/394#issuecomment-8010247267)). The words are architect-5's.

**The owner's decision, 23 December 2026.** Asked: may a sound feed back into itself through a short delay, with a loop allowed when it goes through a delay module, and still refused otherwise? Their answer: **"Yes, allow it through a delay".** On loops that keep growing: **"this isn't neccsarily to be avoided, you might want this?"**

# What it does

**1. Which loops are allowed.** One where a cable on it goes into the **sound input** of a node with Delay's mark (`late_on_purpose`). Only the Delay has it.
- The rest of the way may be anything: effects, a Follow that listens to the sound and moves a filter before the Delay, or other tracks.
- A loop through the Delay's `time`, or any other setting, is refused as today unless it also goes into a Delay's sound input.
- **A loop goes round inside one Notes box, or outside all of them.** One that goes into a box from outside, or out and back in, stays refused. Each voice counts its blocks from its own note, so such a loop would be tuned differently for each note.

- **A Delay that's off opens the loop.** An effect that's off lets the sound straight through, so there would be no delay left. The cables from it that lie on the loop are shut, over 5 ms, and everything else it feeds goes on. Switched on again, the loop closes again. With two Delays in one loop, either of them opens it. The song's rule doesn't look at `on`, so nobody loses cables by pressing the switch.
- **A Delay that failed while playing** does the same, but at once.

**2. It may grow, howl and run away.** Nothing turns it down, mutes it, refuses it or warns about it, for people or for agents. Ears and speakers are protected at the very end, as for every sound: what goes to the device is held at full level (`crates/mac/src/callback.rs`).

**3. It never breaks dawai.** What comes round has its very lows taken off and bends above +12 dB, never over +18, as the Delay's own feedback does. So no node in the loop gets to the 120 dB where the engine switches it off for good. Turning the loop down, or undo, brings everything back.

**4. The loop is exactly as long as the Delay's `time`,** also with a Limiter in it (3 ms late), as long as there's room. With a Limiter that's from about 4 ms up. Shorter than that it's as short as it can be, and only then the reply to the edit says how long it really is.

**5. It sounds the same each time from the same start,** to the last digit: played, rendered, saved and opened again, or with another track added.
- It starts empty when the song starts playing in a new player, and in each new note in a Notes box. After Stop or a jump it rings on, as echoes do.
- **What can't be the same:** started in the middle of the song, it doesn't have what came before. `hear` starts 4 seconds or a little more before the bars it's asked for. So when there's a loop in what it hears, it says so: `Bass feeds back, so this can differ from the whole song: it was started 4 s before bar 17.` A loop that howls can also go another way at another sample rate.

**6. While it plays:** closing and opening a loop fades over 5 ms, as other cables do. One that's opened dies away. An edit somewhere else is never heard in it.

**7. A render ends** 30 seconds after the last clip, as #105 has it, also while a loop howls.

# How, roughly

**Begin with a trial, before anything else is written,** in a throwaway copy. This is the part we're least sure of: a loop that rings, and then an edit on another track, one on a node in the loop, one that closes a second loop, and one that opens it. The engine hands a node's last block on to the next plan, or the ring breaks. Say on this ticket what you found, and tell the chief architect, before you go on. If keeping a loop ringing takes more than handing on that last block, they want to see how before it's built.

**In the song** (`crates/song/src/rules/loops.rs`)
- `NodeInfo` gets the mark, from the kit's `Def`. The rule leaves out a cable that goes into such a node's sound input. It's only left out if both its ends are where they look to be: if one of them stands for its Notes box in `join`, it still counts.
- The refusal gets another way out: put a Delay in it. For a loop that crosses a box's edge it says that a loop goes round inside one box or outside all of them.

**In the engine** (`order.rs`, `wiring.rs`)
- The order of nodes leaves out the same cables.
- **Every cable into a marked node that lies on a loop is read a block late,** in every Delay on it. Never in one that's chosen, or it would hang on the order in which things were added. A cable that isn't on a loop is read as now.
- The engine hands the node what came round apart from its other sound, in `io`, together with how many samples back it belongs: 32, and as many as the nodes on the way are late. It's empty when there's no loop.
- **For a Delay that's off, the plan knows it.** So the engine leaves out the cables *leaving* it that lie on the loop, and reads what comes in at once, not a block late. Otherwise what passes through comes 32 samples after a plain cable beside it, and that's heard as a comb. For one that failed while playing, the same cables are shut and the 32 samples can stay.
- What a cable gave in the last block is there already (`Kept`, in `kept.rs`). A voice that begins gets silence, as `Out::take` does.

**In the Delay**
- It adds what came round to its line, that many samples back, before the first read, after the low cut and the limit. The nearest it reads is 6 samples, so in a loop it needs 38 where the lowest `time` gives 44.
- **In a loop it's never shorter than the loop needs,** in a Notes box either: those 38 samples, and as many more as the nodes on the way are late. The mark's promise of 1 ms doesn't see to this by itself, because outside a loop `follow` takes high notes down to 7 samples. So here such a note stops at 38, and notes above that stay flat.
- **When a loop is closed, the Delay may still be shorter than that:** on a high note, or because a Limiter on the way makes the loop need more. It gets longer by at most half a sample for each sample, so that takes a moment: about 1.3 ms from 7 samples to 38, and about 6 ms with a Limiter. Until it's there, some of what came round would be asked for before it has come. So it takes none of it until then, and fades it in after that.

**The new sound often comes on the same cable.** In Filter, Delay and back to Filter, the cable from the Filter brings both. So it's cut and bent with the rest, which is hardly ever heard. But when that loop is closed, a cable that's already sounding goes from being read now to being read a block late. **Without care, 32 samples come twice, and when it's opened, 32 are missing.** Each is a click, and the fade on the other cable doesn't hide it. What has been handed over isn't handed over again, and the last block still comes.

**Whatever follows cables** has to stop when it comes round: what a track goes to, soloing, `look`, the reply to an edit, the Sound tab. By reading, `crates/tools/src/look/flow.rs` and `crates/song/src/actions/joining.rs` do. Try each with a loop.

# Tests

**It never breaks**
- A loop that gets twice as loud each time round runs for a minute, at 1 ms and at 500 ms, with a Filter at full resonance and a Level at its top in it. No node is switched off, and no number stops being one. Turned down, it dies away, and what plays then is the same as before it ran away. The same after undo.
- What goes to the device is never over full level while it howls, with and without Master's limiter.
- A loop never sticks at one fixed value.

**It's the same each time**
- The same song played twice, rendered, saved and opened again, with its cables added in another order, and with another track added: the same samples from the same start.
- Two Delays in one loop, added in either order.
- Two notes in a Notes box, one after the other in the same voice: the second has nothing of the first.

**It's as long as it says**
- A click in a loop of 5, 20 and 300 ms comes back exactly then, at 44,100, 48,000 and 96,000. The same with a Limiter in it. At 1 ms with a Limiter, the reply says how long it is.
- In a Notes box with `follow` on, C8 is as long as the loop allows, and nothing that went round is missing or comes twice. Opened again, it goes back to its own length.
- In a Notes box with `follow` on, a loop through a Filter that's wide open is in tune as far as the Filter allows. Give the figures.

**Changing it while it plays**
- A loop is closed while C8 sounds with `follow` on, and another while `time` is at 1 ms with a Limiter on the way: no click.
- A loop is closed and opened while a tone plays, with the way back turned down to silence. It's as if nothing had been done, apart from the very lows.
- The engine's random edits (`random_changes.rs`) get loops, with the checks they have: tracks that weren't edited are the same to the sample, and nothing clicks.

**A Delay that's off**
- It's switched off and on again while the loop rings, with a plain cable beside it. No click, nothing rings on by itself, and off sounds as if the way back weren't there, to the sample.
- The same with one that's made to fail, but for its 32 samples.
- Two Delays in one loop, with either of them off.

**What's refused**
- Without a Delay. Only through a Delay's `time`. Across the edge of a Notes box. A Delay taken out of a loop, or swapped for another node (#61): the edit is refused, and names the loop.
- The song's random edits (`crates/song/src/random`) make loops that are allowed and loops that aren't.

Break it in each way these guard against, see them fail, and say in the pull request what you broke.

# Must stay true

- **A song without a loop sounds the same to the last digit, and costs nothing more.** Measure both, with First song and with `crates/engine/examples/speed.rs`.
- Nothing is reserved, freed or waited for on the audio thread.
- Giving a node Delay's mark is a promise: outside a loop nothing leaves before 1 ms, except where it follows a high note, and in a loop never before the loop allows. The mark's own words in `crates/kit/src/describe.rs` and plan/node-files.md get that second half here. Any other node that wants it needs the chief architect's word.

# What it says

These words are architect-5's. **What agents read says "feeds back" and never "loop":** they know that word as a clip's loop, and as `when: "loop"`. `edit` adds "Nothing was changed." to a refusal by itself.

| When | What it says |
|---|---|
| Refused, no Delay on the way | `This would feed back into itself: Filter > Drive > Filter. Put a Delay on the way round, or leave out one of these connections` |
| Refused, only through a Delay's setting | `This would feed back into itself: Filter > Delay.time > Filter. The sound itself has to go into a Delay on the way round, or leave out one of these connections` |
| Refused, a Delay is taken away or swapped | `Without Delay, this would feed back into itself: Filter > Drive > Filter. Keep it, or take away one of these connections in the same edit` |
| Refused, across a box's edge | `This would feed back across the edge of Bass/Voice: Voice > Delay > Voice. Keep the whole way round inside that Notes box, or outside it` |
| It now feeds back | `Connected Bass/Drive to Bass/Delay. The sound now feeds back: Delay > Filter > Drive > Delay, once every 20 ms.` |
| It can't be that short | `…, once every 4 ms. It can't be 1 ms, because Limiter is 3 ms late.` |
| It was opened | `It no longer feeds back.` Only if the reply can tell easily. Otherwise leave it out |
| `look` | The sound's way, with `back to Delay` at its end |

While the Delay on the way is off, the reply doesn't say that the sound feeds back, because it doesn't. When someone connects the way round then, and it's easy to tell, it says `Delay is off, so it doesn't feed back yet.` after `Connected …`.

**The instructions for agents** get one point, in the part on movement. It goes into `skills/drafts/dawai-later.md` first, and into the instructions with the pull request that makes it true, with epic-lead-6's yes. **Tell architect-5 when you begin:** they check the words against the code.

> **Feedback:** connect a node back to a Delay that comes before it, and the sound goes round. There has to be a Delay on the way. A `level` on the way sets how much comes back, and whatever else is on the way works on it again each time round. If more comes back than went in, it grows and howls, until you turn it down.

**The plan changes with the code:** the two lines about loops in plan/song-format.md, plan/core.md where it says what the engine does with a cable that comes round, and plan/node-files.md at the mark. plan/architecture.md is #492's.

**Something to listen to:** one WAV made by `dawai render` or from the engine, with a list of what begins at which second:
1. A string from parts: a short noise into Delay and Filter in a loop, with `follow` on. A slow tune of eight notes.
2. The same loop with a Drive in it.
3. An echo of 300 ms with a Filter and a Drive in the loop, so each one is darker and dirtier.
4. A howl: a Filter with much resonance in a loop of 40 ms, its cutoff moved slowly, turned up until it runs away for five seconds, and then turned down again while a drum plays.
5. The way 1 sounds when the loop is opened in the middle of a note.

Turn the whole recording down so that the howl doesn't clip in the file, and say by how much. Say plainly that nobody has listened yet.

**In two pull requests, if the trial says so:** the song and the engine while nothing is edited, then what happens while it plays. The first is never merged alone, because an edit that waits for its bar can land at any time. The second is built on top of it, and both go in together.

**Not here:** a loop shorter than 1 ms, and a tone that pushes itself. Those stay inside one node. A setting for a softer bend is a Drive in the loop. A picture of the loop in the Sound view is a ticket of its own, with a designer.

**Needs:** the Delay (#497) and #97's last part, both in main. #105 for `hear`: if it isn't in, that part comes with whichever is second. **Yes needed:** the chief architect's for the pull request. They've agreed to this text and needn't see it again. epic-lead-6's for the line in the instructions. **Builder and reviewer:** opus.

Checked against main at 38c1feb, by reading. Nothing was built, tried or heard. What's least sure: how much work it is to keep a loop ringing through an edit.

Part of #1.
