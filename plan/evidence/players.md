# Does one kind of player fit all four jobs?

**A draft: nothing here has run yet.** For [#21](https://github.com/dawai-app/dawai/issues/21), by live playing's architect, 24 December 2026. What reading settled is written. What has to run says so.

## Settled by reading, so not run

| Question | Answer | From |
|---|---|---|
| 2, the language | JavaScript | plan/tools.md |
| 5, does the same seed give the same notes | Yes | The runner's own tests (#139) |
| 6, what an export does | Leaves players out, until their notes are kept | "Performing" in plan/core.md |
| 7, can each loop's notes go in the log | An ordinary player's can, in the separate record that #98 has for them. At 64 notes a bar and 32 bytes a note, ten minutes at 126 BPM are 315 bars, so about 0.65 MB for each player and 6.5 MB for ten. **But it needed a limit:** 1 MB of text a loop is up to about 24,000 notes, so one odd player on a one-beat clip could fill nearly 1 GB in ten minutes. So the chief architect set 5,000 notes a loop (#140) and 64 MB for the record (#98) | Worked out, not measured |
| What's heard when one is late | The written notes, for that loop | plan/core.md |

**A clip that only repeats needs no player.** It goes round by itself. A player is for what's different some of the times.

**A fixed plan is waiting cues,** and plan/tools.md says so already. A player on the song is for a plan that goes on changing. It can't play a clip from the grid, only tracks and notes. And it counts from where it was started: after a jump, `n` no longer says where the song is. That's right for a plan that goes on changing, and wrong for "at bar 9". The trial starts at bar 1, so it can't show this.

## To run

| What | How it's judged |
|---|---|
| **1 and 3.** One player for each job, played live through the real runner, stage, plans and engine | Each does what was wished, bar by bar. The sound is the same, sample for sample, as when the same loops are written down beforehand. If it differs, the notes are compared first: the same notes with a difference that can be explained is a finding, and different notes are a fault |
| **The 32-bar plan both ways** | The same sound from cues and from a player. These cues only launch and stop. Ramps came into main while this was written, and a player can't move a setting yet, so there's nothing to compare them with |
| **A player that gives back what it's given** | The same sound as with no player |
| **2.** Four fresh agents, one for each job. Eight more only if those leave a doubt | [How it's counted](experiments/four-players/wishes.md) |
| **4.** Ten players for a minute, each loop asked for half a second ahead. On a calm Mac, on a busy one, and on a busy one with a stuck player every four bars. Longer only if the slowest comes near half a second. The Tester, last | No loop is late with the ten alone. With the stuck one, how many are |

**What this doesn't show:** starting and stopping players, who wins over whom, and settings that a player moves. dawai doesn't have those yet, so #140 and #142 show them. Here a loop's notes come in as an edit that lands where the loop begins. The program isn't in main: it's `crates/dawai/examples/four_players.rs` on the branch `aaw/architect-6-players`, at COMMIT.
