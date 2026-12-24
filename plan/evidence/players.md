# Does one kind of player fit all four jobs?

**Yes, for notes.** For [#21](https://github.com/dawai-app/dawai/issues/21), by live playing's architect, 24 December 2026. One player for each job, which I wrote, ran through the real runner, stage, plans and engine. Four fresh agents each wrote a working one on their first go, but theirs only ran in the runner.

**Not shown here:** an agent's own player with sound, starting and stopping players, who wins over whom, and settings that a player moves. dawai can't play players yet, so #140 and #142 show those. Nobody has listened to it: everything was compared by numbers.

## The four jobs

**I wrote these players myself.** The melody's stands in for an agent's. Each ran live for 32 bars. Each loop was asked for half a second ahead. The sound was then compared with the same loops written down beforehand.

| Job | Does what was wished, bar by bar | Against the same notes written down |
|---|---|---|
| Hats that vary every four bars, on a clip of one bar | Yes | The same, sample for sample |
| The same, on the whole song | Yes | The same |
| A clip that repeats, every fourth time an octave up | Yes | The same |
| A 32-bar plan, on the whole song | Yes | The same, and the same as from three waiting cues |
| A melody of its own | Yes | The same |
| A player that gives back what it's given | | The same as with no player |

61 seconds of sound for each. The comparisons ran at least twice and gave the same result.

**A player's old notes mustn't be deleted when its next loop comes.** At first the trial took a loop's notes out of the clip and put the next ones in. The engine rightly fades the tail of a note that's deleted, so the last hat of a loop, and most of all a slow pad, was cut short. The difference was at most -49 dB, with the song at -1. Once each loop came as something new beside the old one, it was gone. So a note whose loop is over must never look deleted, and #140 has a check for it.

## Four fresh agents

Sonnet, one for each job. They got a [draft help page](experiments/four-players/page.txt) and what dawai would answer, and nothing else. [What they were asked, and how it's counted](experiments/four-players/wishes.md). [What they wrote](experiments/four-players/first-agents/).

**All four had a player that did what was wished on their first go.** That shows it can work, not how often: it's one agent for each job.

**Their players never went through the engine,** though #21 asked for one that does. The real runner ran them for a number of loops, and the notes they gave were judged against the wish. In the engine, any player's notes are just notes, so I expect no difference, but it isn't shown. Once #140 is in, player-1 has a fresh agent write one and play it.

They were also asked what was unclear and what they missed. That question invites wishes, so none of these counted as a doubt, and the other eight agents didn't run.

| What they said | How many of the four |
|---|---|
| "Added the player, stopped": does it have to be started, and how? | 3 |
| Two loops don't show what comes later, and a count of notes doesn't show which. They'd like to choose the loops, or see the notes | 4 |
| Which bar of the song this is. All three counted with `n`, and saw that it's wrong if the player starts somewhere else | 3 |
| Whether capitals matter in a track's name | 3 |
| `random(block)`: luck that stays the same for four loops | 1, the one with the hats, who wrote their own luck instead. So did I |
| Remembering the loop before | 1, for a melody that answers itself |

**Nobody stumbled over nothing being remembered.** The page says so, and all four used `n`.

**What came of it** ([the chief architect](https://github.com/dawai-app/dawai/issues/21#issuecomment-8027322612)): a player is also given `bar`, the song's bar in which its loop begins, and `random(k)`, luck that's the same in every loop for the same `k`. The reply says that it still has to be started. All three are in #140.

## Settled by reading, so not run

| Question | Answer | From |
|---|---|---|
| 2, the language | JavaScript | plan/tools.md |
| 5, does the same seed give the same notes | Yes | The runner's own tests (#139) |
| 6, what an export does | Leaves players out, until their notes are kept | "Performing" in plan/core.md |
| 7, can each loop's notes go in the log | Yes, in the separate record that #98 has for them. At 64 notes a bar and 32 bytes a note, ten minutes at 126 BPM take about 0.65 MB for each player. One odd player could have filled nearly 1 GB, so a loop is now 5,000 notes at most (#140), and the record 64 MB (#98) | Worked out, not measured |
| What's heard when one is late | The written notes, for that loop | plan/core.md |

- **A clip that only repeats needs no player.** It goes round by itself. A player is for what's different some of the times.
- **A fixed plan is waiting cues,** and plan/tools.md says so already. A player on the song is for a plan that goes on changing. It can't play a clip from the grid.
- **A plan by `n` counts from where the player was started.** After a jump, `n` no longer says where the song is, and that's what `bar` is for. The trial starts at bar 1, so it doesn't show this.

## Is half a second ahead enough?

**Yes, also beside other builds.** Ten players for a minute, five on short clips and five on the whole song, often all from the same bar line. In Docker on the owner's Mac. The first two runs had two builders at work beside them, with a load of 22 to 27 on 10 processors. One run of each.

| | Loops | Late | Middle | 99 of 100 within | At most |
|---|---|---|---|---|---|
| Ten players | 158 | 0 | 4.4 ms | 17.2 ms | 24.1 ms |
| And one that gets stuck every four bars | 158 | 0 | 7.3 ms | 224.7 ms | 225.7 ms |
| Ten players, with nothing heavy beside them | 158 | 0 | 3.4 ms | 14.4 ms | 15.4 ms |

The time is from asking for a loop to having its notes. A stuck player holds up all that wait behind it, once: the 7 stuck ones were all stopped. #139 once saw that take 417 ms, so with a stuck one half a second is enough, but not by much.

**Not tried:** dawai's own program on the Mac outside Docker, with sound. #140's checks do that.

## A jump under a launched clip

Something else, tried with the same program because the chief architect asked. A launched clip has to play on as if nothing happened when the song jumps under it.

- **It does, to within a quarter of a millisecond.** With only the kick launched, each hit after a cue's jump came 0 or 1 sample later than without one. After a jump by hand, each came 11 or 12 samples earlier, because the song starts again on a whole tick. The hits themselves were the same. So nobody hears it.
- **A held note isn't touched.** With the pad, the first difference was at the next new chord, one beat or more after the jump.
- **New notes sound a little different after a jump,** where a sound has luck in it, such as saws that don't start together. That's as planned: a note's luck goes by its place in the song.

One run of each.

## The program

It isn't in main: `crates/dawai/examples/four_players.rs` on the branch `aaw/architect-6-players`, at a94a701c. dawai can't play players yet, so a loop's notes come in as an edit.
