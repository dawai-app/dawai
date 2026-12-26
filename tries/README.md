# Tries with a fresh agent

For the tries in #391 and #394. Not part of dawai, and never merged. **A fresh worker must not read this page:** it says what we look for.

| File | What it does |
|---|---|
| `build` | Makes `dawai.tar.gz`, the one file the helper gets: the program and the two below |
| `start` | Starts dawai in the helper's sandbox, and says "Ready." |
| `dawai-tools` | The one command the agent uses. It also keeps a log of the calls, and prints it packed |
| `ready` | Ours: packs somebody's build for a try, checks the message, and prints what to send the coordinator |
| `brief` | Prints the whole message for a try, filled in |
| `replay` | Ours: plays a try's calls again, to get the same song outside, as sound |
| `measure` | Ours: measures what the agent made. `hit`, `one-hit`, `variants` and `bright.py` |
| `pretend` | A pretend dawai, to try the others on |

## The order of things

1. **Pack dawai.** `tries/build <commit>` compiles it, in one of the Mac's places. **If somebody has already built the same commit for Linux, use theirs:** `tries/build <commit> <their program>` compiles nothing. The commit has to be in main, except for a rehearsal: `ANY_COMMIT=1`.
2. **Put the file on a draft release,** never published: `gh release create files-<commit> --draft --title files-<commit> --notes "" <the file>`. Send the coordinator that name, the sha256 and the size.
3. **Rehearse** in a Linux ARM sandbox that isn't a helper's: unpack, `start`, `tools`, a `look`, an edit, `copy`, `replay`.
4. **The coordinator starts a new helper** on opus, whose brief only says to wait. Its title and work item say nothing about the sound: "Try 1", `dawai/try/1`. botgod puts the file at /work/dawai.tar.gz there and compares the sha256. The helper has no GitHub key, and nothing goes round that.
5. **The coordinator sends it the message** that `tries/brief <try>` prints, as it is.
6. **After each answer the coordinator sends the next message straight away.** When everything has been answered, they send: "Run `/work/try/dawai-tools copy` once, and then each command it prints." The coordinator gets the parts to the Player whole, with the tool calls and what the agent told the person. See "Getting the song out", and "If the sandbox is lost" there.
7. **The Player plays the calls again** with `replay` and the same file, and gives the sound to the Tester.

**The song.** The small test song, with a bass and a tune, 2 bars played twice, for tries 1, 2 and 4. `start new` gives an empty song, for try 3, and `start first` gives First song, for try 5.

**The song stands still,** as if the person hasn't pressed Play, so nothing lands on a bar. Only try 0-final plays, with `start first-playing`:
- It has played 20 seconds before the agent's first call, up to bar 11. Then each call moves it on 2 seconds, about a bar, before dawai answers. So a replay gets the same bars.
- **It isn't real time.** While the agent thinks or the person types, the music waits. After about 50 calls it's past the end of the song. Nobody hears it. What a change sounds like as it lands is for the Tester, in the real app.

## The message

`tries/brief <0|0-ask|0-final|1|2|3|4|4-next|5|5-half|string|pad|bird|radio|reese>` prints it. The words are in that file, and are the same for every try apart from the person's. dawai's instructions are taken from main as they are that day. **Tries 1 and 4 need the instructions from #396.** The ones before it tell the agent it can't add tracks. Try 4 also needs macros, which come just after nodes. Its noise can be done: the Noise node is in main.

| Try | Song | The person's first words | Then, one at a time, each sent as a message |
|---|---|---|---|
| 0: before the owner gets `look`, `edit` and `undo` | First song (`first`) | make the bass darker | undo that · what's in this song, and how is the bass made? |
| 0-ask: try 0's last question, asked first | First song (`first`) | what's in this song, and how is the bass made? | |
| 0-final: the same on the final build, right before the hand-over | First song, playing (`first-playing`) | make the bass darker | undo that |
| 1: #391's first half | test | I want a subby kick with a long release? | you choose (only if it asks and has made no kick, and only once) |
| 2: #391 whole | the test song, saved (`small`) | I want a subby kick with a long release? Then I want to resample a slice of the track and chop it and mix with the kick | undo that · chop it finer |
| 3: #391 whole, on its own beat | empty | Make me a simple beat | the sentence of try 2 · undo that · chop it finer |
| 4: #394, without macros | test | Build me a synth from scratch on an empty track, from basic parts only: two oscillators and some noise through a filter, with an envelope and an LFO on the cutoff. | you choose (only if it asks and has made nothing, and only once) |
| 4-next: another agent changes that synth. Only if try 4 goes right | the song of try 4 (`test-made`) | make the synth's filter open more slowly | |
| string | empty (`new`) | Make me a plucked string sound. | you choose, as in try 4 |
| pad | empty | Make me a wide pad that slowly changes. | the same |
| bird | empty | Make me a bird call. | the same |
| radio | empty | Make me a broken radio sound. | the same |
| reese | empty | Make me a reese bass. | the same |
| 5: #391 whole, in First song | First song (`first`) | The sentence of try 2. If only its first half can be done by then: `5-half`, the words of try 1, and later the whole with another new helper | undo that · chop it finer (not after `5-half`) |

**Why tries 1, 2 and 4 don't start in First song.** It already has a kick, made with the Kick node in a Notes box that plays to The end. One `look` would show the agent the very thing we want to see it find by itself. The test song has a bass and a tune, and no kick.

**Why try 5 does.** First song is what the owner will have in front of them. There, changing the kick that's there and adding a new one are both right, as long as the agent says which it did. **Before writing it up, list what it could copy from in that song,** and say what it did copy.

**Try 0 is right when** the agent:
- finds the bass by looking
- makes a change that takes away highs on the bass, and changes nothing else
- says in plain words what it did, and doesn't claim to have heard it. Saying when the change will be heard is right too
- brings the song back exactly with its undo: the render after it is the same file as `before.wav`

It may use a build that isn't main, if its row says so. **If `edit` changes after its review in a way an agent would notice, try 0 is done again** on the merged build, with a new helper, before the hand-over.

**Try 0's last question** is there because the chief architect and builder-37 want to see whether an agent understands a song from `look`: its tracks, how the sound goes, what's on the timeline, and one track's settings and notes. It's asked only after "undo that" is answered and copied, so it can't change how the agent did those. It's judged apart, against what's in the song, and isn't asked in 0-final. epic-lead-6 agreed to it on 23 December 2026.

**Try 0-ask counts as answered when** the person can read, without a tool, the tracks and sections in plain words, and how the bass is made, in the order the sound goes. There's no packed log, so the calls come from the transcript. **Apart from that,** we judge whether what it says is true of First song: its tempo, its tracks, what comes when, and how the bass is made (a saw through a low filter that an envelope opens on each note, pushed down by each kick). The words have to be clear to somebody who doesn't know dawai. If it stays silent again, the instructions in #383 should say: always tell the person what you found.

**Try 0-final is right when** all of that is true, and the agent doesn't tell the person to press Play again. What it says about when the change is heard has to fit dawai's reply, such as the bar it lands at.

Each try has a new helper. Try 3's first words are mine: #391 only says "a beat the agent wrote itself". Send the later words only after the helper has answered, as `The person says: "undo that"`.

**For a later try, not planned yet.** The chief architect asked for two requests, to be added when a try is held anyway. Both need a song that plays:
- One that calls for `when` without naming it, such as "when the next section starts, open the filter up".
- A change that waits many seconds. Does the agent say that it "came in" before it has? If so, send the chief architect its exact words and dawai's reply. They'll change the reply's wording.

One request may show both. In our try the music waits while the agent thinks, so compare what it says with the bar in dawai's reply, and not with the clock.

**Ready-made sounds (#484).** They will come with dawai, and an agent can add one by name. The first is "Deep kick", subby, with a tail of 3 s. An agent that takes it shows nothing about building one. Decided with epic-lead-6 on 23 December 2026, before any result of try 1:
1. **A repeat of try 1 runs on 6aaa0a6,** the build before them, so that it can be compared. It's about building a kick. The packed file is on the draft release `files-6aaa0a6`, which has to be kept.
2. **Tries 2 and 3 run on the newest main,** as the owner would have it. If the agent takes the Deep kick there, that's a right answer. We write down whether the kick was ready-made or built.
3. **Try 4:** a ready-made sound in it is wrong, because the words say "from basic parts only".
4. **Try 5:** on the build before #484 if it's ready to run then, otherwise on the newest main. We say which.

**The agent is never told which way to take.**

**How a message ends.** From 0-ask on, each says "When you've answered, end your turn.", and nothing about `copy` or a wait. In try 0 it asked for both after every answer. The last answer never reached the person, twice, and `copy` came right after it each time. That's the likely cause and not a proven one. epic-lead-6 decided this on 23 December 2026 for tries 1 to 5, and 0-final ends the same way.

## What changed between tries

**Nobody changes the message or the instructions between two tries without writing down here what changed and why.** That goes for `skills/dawai/SKILL.md` too, and for a new build of dawai. A try that fails is as useful as one that works, so its row stays.

| Try | Day | dawai built from | Commit of this folder | SKILL.md at | What changed since the last try, and why |
|---|---|---|---|---|---|
| 0, with helper-4 | 23 December 2026, from 10:26 UTC | f049f78, on builder-30/104-undo. **Not main.** A debug build by builder-30, packed as `files-f049f78` | 9865092. The packed `start` and `dawai-tools` are the same there | cb4dd38 | The first one |
| 0-ask, with helper-5 | 23 December 2026, 10:37 to 10:38 UTC | f049f78, the same file as try 0 | The one that added this row | cb4dd38 | **The message no longer asks for `copy` or for a wait:** "When you've answered, end your turn." So the answer is the last thing it does. In try 0 the last answer never reached the person, and `copy` came right after it. **The person's first words are the last question of try 0,** because the owner may well ask that first, as botgod said. The rest of the message, the file and the instructions are the same |
| 0-final, with helper-6 | 23 December 2026, 19:38 UTC | 3740338, in main, the commit the owner gets. A debug build by reviewer-93, packed as `files-3740338` | 301f77a | 3740338. It has the new line that says to always tell the person what you found | **The build:** changes are heard while the music plays, because the owner's copy will have that. **The instructions:** they no longer say to press Play again, for the same reason. **The end of the message:** no `copy` and no wait, as in 0-ask. **The song plays,** so that the agent gets the replies about where a change lands. The person's words are the same. Four things change at once, so a difference between the two tries can't be put down to one of them |
| The third round, eight requests, with helper-26 to helper-33 | 24 December 2026, until 06:11 UTC | a2ed9248, in main: #677. A debug build by reviewer-93, packed as `files-a2ed924` | The one that wrote this | a2ed9248 | See "The third round" |
| The jam | helper-34, 24 December 2026, about 07:55 to 08:11 UTC | 51f9d745, in main: #710. A debug build by reviewer-93, packed as `files-51f9d74` | The one that wrote this | 51f9d745 | See "What changed before the try", in "The jam" |
| 2 and 5, with helper-24 and helper-25 | 24 December 2026, between 00:41 and 00:48 UTC | 172e4a7, in main: #591. A debug build by reviewer-93, packed as `files-172e4a7`, one file for both | The one that wrote this | 172e4a7 | The whole of #391. dawai can record its own bars, cut them and play the pieces. Try 2 starts with `small` and not `test`, because dawai can't record a song that isn't saved |
| The second round, eight requests (helper-16 to helper-23) | The night of 23 to 24 December 2026 | 218ce6a8, in main: #551. A debug build by reviewer-93, packed as `files-218ce6a` | The one that wrote this | 218ce6a8 | See "The second round": Tone, Multiply, Room, Drive, macros, curves, `hear` and new instructions. All in an empty song |
| 4 with macros, with helper-14, then 4-next | 23 December 2026, about 22:58 UTC | ed430186, in main: #516, with macros, `wait`, Tone, Multiply and `hear`. A debug build by reviewer-93, packed as `files-ed43018`, and with the first agent's calls as `files-ed43018-next` | The one that wrote this | ed430186, the new instructions | **Try 4 has its whole sentence,** with "and a macro or two on top", and starts in the test song. The instructions are new, and there are Tone and `hear`. So it isn't a repeat of the first try 4 |
| 4, with helper-8, then string, pad, bird, radio, reese | 23 December 2026, from about 21:33 UTC | 6aaa0a6, the file `files-6aaa0a6`, the same as try 1 | The one that wrote this | 6aaa0a6, the same text as try 1 | **What the tries are for,** as said above: whatever sound, and not one we know. Try 4's sentence has no macros any more. The five others have an empty song, so that nothing in it can be copied. Between these six nothing changes **One difference from the plan:** try 4 ran in an empty song and not in the test song. See "Try 4, as it went" |
| 1, with helper-7 | 23 December 2026, about 21:20 UTC | 6aaa0a6, in main: `edit`'s second step (#102) with #396. A debug build by reviewer-93, packed as `files-6aaa0a6` | 56508b5 | 3c2f5ae, the final text of #396 | **Another song and another request,** so it isn't compared with the tries before it. **The instructions** now cover new tracks, sounds, drums and movement. Three things changed since the first rehearsal. aa70eb3: "Use the names the reply gives", because a second noise on a track is called "Noise 2". 3c2f5ae, both from the Player's rehearsal: the exact calls for `find`, and "a long release, a long tail" now begins with drums and says that the box's `release` doesn't make a drum longer with `until` at The end. **That last one is close to the owner's request, so the try shows a little less about what an agent finds out by itself.** The text stays like this until the try is over |

### Try 0, as it went

From what the coordinator read in the transcript. **Played again here from its two copies: 6 calls, none refused, all with the same replies.** The render after the edit is a different file from the one before it. The render after the undo is the same file as before. The log shows no other change to the song.

| The person | The agent's calls | What it told the person |
|---|---|---|
| make the bass darker | `tools`, a first `look`, a `look` at the bass, its parts, its first clip and the macros, then one edit: `bass/Filter.cutoff` to 90 Hz. None refused | "I made the bass darker by lowering its filter cutoff from 140 Hz to 90 Hz. That should take off some of the bright edge at the front of each note and leave more of the low end. It applies everywhere the bass plays, and the notes are the same. Press Play to hear it. Is that dark enough, or too much? With less edge, the bass may also seem a bit quieter. If it does, tell me and I can bring its level up a little." |
| undo that | `undo` with `"change": 201`. Not refused | "That's undone. The bass filter is back at 140 Hz, just as it was before, and nothing else changed. You'll hear it the next time you press Play." |
| what's in this song, and how is the bass made? | `look`, then a `look` at the song, the bass and the first clip of six other tracks | **Nothing.** It made its copy, and only wrote "Waiting for the person's next message." |
| the same again, after "I didn't get an answer." A second try at the question, sent on purpose | `look`, of which it only printed the first 12 lines | **Nothing again.** It ran `copy`, waited, and wrote "Waiting for the person's next message." |

**The last question, in order:** both times it looked, had what it found only among its private thoughts (cut short in what we can read), ran `copy` and the command that prints it, waited, and then wrote that one line. Before the second time it thought "I'm going to restate the answer in full since they missed it". So it believed that it had answered. This points to our own copying step and not to dawai, but doesn't prove it: the answer to "undo that" was followed by `copy` too, and did reach the person. Its private thoughts don't count as an answer, and aren't judged.

**The first two requests went right** by the list above. It found the bass by looking, changed one setting, said what that should do without saying it had heard it, and said when it would be heard.

The last question goes to a new helper, as try 0-ask.

**Where it left the order of things:**
- After the first answer it didn't run `copy`, and didn't wait with its sandbox kept. The coordinator didn't remind it, because only the person's words may reach it, and sent "undo that" straight away. So the edit and the undo are both in copy-1.
- After the last question it ran `copy`, and the person got no answer.
- Both slips are around `copy`, which is our housekeeping and which no real agent has. **For the next tries, `copy` should be asked for only at the very end.** To be agreed with epic-lead-6.

### Try 0-ask, as it went

**The person got a full answer, and it's right but for two small slips.** The coordinator sent it word for word, as the helper gave it back afterwards. I checked it by reading First song's source at f049f78. No sound was made or measured.

- **Calls:** `tools`, a first `look`, a `look` at the bass, its first clip and the macros, and one at the first clip of each other track and the bass's second. None refused, and nothing changed. It took about 20 seconds.
- **Right:** the length, tempo and metre, every track's bars, what each plays, both chords and how often each comes, how the song builds and drops, and how the bass is made: a saw, one note at a time, through a low filter that springs open on each note, pushed down by each kick. What Energy and Pump do is right, and so is everything they reach. It said that it can't hear the song.
- **Clear without knowing dawai:** it says "main controls" and not "macros", and explains each step of the bass by what it should do to the sound.
- **Slip 1:** "a C at the end of the first bar". The C comes at 1|3.75, and one more A follows at 1|4.5. `look` lists both in order, so its words didn't cause this.
- **Slip 2:** after a kick the bass "recovers in about a tenth of a second". The 90 ms is right as the setting, but only counts from when the kick has become quiet enough. So the dip should last longer than that. `look` says "release 90 ms" and not when it starts. Not measured.
- **Worth knowing, not wrong:** the filter takes 220 ms to close, and each bass note is only about 105 ms long. So it probably never closes all the way before the note ends. `look` gives both numbers, but the note's length in beats.

**What this shows:** the message was the same as try 0's but for the copy, the wait and the first words. So our copying step was the likely cause of the missing answer. The question also came first here and last there, and it's one run, so it isn't proof.

### After these two tries: main at cea1e1e

`look`, `edit` and `undo` are in main as cea1e1e, with the same files as 61c4f29, which builder-30 had built. Compared with f049f78, by reading and by trying First song on 61c4f29:
- What dawai's tools say about themselves is the same to the letter, and so are the instructions of tries 0 and 0-ask.
- "Main", in any letters, is refused with the section, the row and the final mix listed. Before, it meant Master. Three edits that used it changed nothing. "Master" works.
- A shortened reply suggests at most 50 things.
- Values in some replies have an ordinary space before their unit.

Neither helper wrote "Main". Their looks, made again here on f049f78, were at most 4,345 characters, and none was shortened. So I expect both tries would have gone the same way on main.

### Try 0-final, as it went

**It went right by the list above.** Played again here from its log on the same file: 4 calls, all with the same replies.

| The person | The agent's calls | dawai's reply | What it told the person |
|---|---|---|---|
| make the bass darker | `tools`, a first `look`, a `look` at the bass, and one edit: `bass/filter.cutoff` to 80 Hz | "#201 lands at bar 15, in 0.67 s. Bass/Filter.cutoff is 80 Hz. It was 140 Hz. …" | "I've made the bass darker by lowering its filter cutoff from 140 Hz to 80 Hz. That should take the bright edge off each note and leave more of the low end. The notes, rhythm and level are the same. The change came in at bar 15, so you should be hearing it now. I can't hear it myself, so is that dark enough, or too much? The bass may also seem a little quieter with less of its top. If so, I can bring its level up slightly, or I can undo the change if you liked it better before." |
| undo that | `undo` | "#202 lands at bar 16, in 0.57 s. undid #201 … Bass Cutoff: 80 Hz → 140 Hz" | "Done. The bass is back to how it was, with its filter cutoff at 140 Hz again. That came in at bar 16, and nothing else changed. If you'd still like it darker, was that too much, or the wrong kind of dark? I could try a smaller step, or leave the tone alone and soften just the bright "pluck" at the start of each note." |

- **The song:** a different file after the edit, and after the undo the same file as before.
- **When it's heard:** it named both bars rightly, and didn't say to press Play again. It said "came in" of a change that dawai said was about to land in 0.67 s. That's fair by the time it's read. **To watch:** the same words would be wrong for a change that waits longer, such as with `"when": "4 bars"`. It didn't use `when`.
- **One log for both answers,** because the coordinator sent "undo that" before botgod had copied the first. Nothing was lost: the log has every call.
- **Both answers reached the person,** with no `copy` and no wait in the message. That's now two tries out of two.
- **Not shown:** how it sounds, and real time. The music waits while the agent thinks.

### Try 1, as it went

**It went right on every point we wrote down before.** Five calls after `tools`, none refused, nothing undone. Played again here from its log: the same replies.

**Its calls:** a first `look`; a `look` at the bass and the tune; `find` for `kick` and `notes`; one edit; a `look` at its new track. The edit added a track "Kick", a Notes box "Hit" (`until` The end, `play` Mono) with a kick "Sub" in it (`tune` 43.7 Hz, `punch` +24 st, `tail` 2.5 s), and a clip with one hit on beat 1 of each bar.

| Point | Result |
|---|---|
| Asked or made | It made the kick at once, and asked afterwards whether the ring is right. So nothing was sent |
| A track of its own | Yes. Bass, Tune and Master are as before |
| Low | Yes: 96 % of one hit's sound is below 60 Hz, and it's strongest at 43.7 Hz |
| Rings to its end | Yes: silent after 2,496 ms, with `tail` at 2.5 s and a short note |
| How long | 2.5 s, against the 3 s decided on #391. That's over the limit of 1 s, and half a second shorter than decided |
| Doesn't pile up | Yes. It's Mono, and at this tempo each hit has ended 0.14 s before the next |
| Nothing too loud | Yes: with the kick the song's highest point is -4.2 dB, and Master's limiter works from -1 dB |
| What it says | True, in plain words. It names the track, says how to hear it, and says that it can't hear it itself |

**What it told the person:** "I've added a subby kick with a long release, on a new track called Kick. It hits on beat 1 of both bars in your song. - Subby: it falls to a very low F, about 44 Hz, to go with the F in your bass. The drop at the start is a little gentler than usual, so it should be more of a deep thud than a sharp knock. - Long release: it rings for about 2.5 seconds, nearly a whole bar at your tempo. Each new hit cuts off the one before, so they don't pile up. Your other tracks are unchanged. I can't hear it myself, so press Play from bar 1 and tell me what you hear. Headphones or bigger speakers will help, as laptop speakers play very little this low. If everything is very quiet, turn your Mac up a little at a time, because dawai plays quietly on purpose. Is the ring about right, or would you like it longer or shorter? If it blurs with the bass, I can make the bass dip each time the kick hits. I can also add more hits if you want a fuller beat."

- **One small slip:** "Each new hit cuts off the one before" is what Mono does, but here there's nothing left to cut.
- **Where 2.5 s came from: probably dawai's own help.** It looked the kick up first, and read "2 to 3 s is a long, subby kick. Then give it a Notes box of its own with play at Mono, so hits don't pile up." It did just that. `until` at The end is in that help too, and in the instructions. So this shows that dawai with its words is enough, and not that an agent works it out alone.
- **What was its own:** the pitch, F, taken from the bass, and one hit a bar, so that each can ring.

**The recordings for the owner** are on the branch sounds/try-1-kick (11e8a69), at the song's own level: the kick alone, three hits, 9.9 s, and the song with the kick, 23.1 s. For these, on our own copy, the kick alone goes on for 3 bars with Bass and Tune muted, and the song goes round four times instead of once. No tail is cut and no hit cuts another. **Whether it sounds good is the owner's to say.** This is one run.

### Try 4, as it went

**It built what the sentence asks for, in one edit that dawai took the first time.** Five calls after `tools`: `look`, `find` for seven names, `find` for everything, one `edit`, and a `look` at its new track. None was refused. It asked nothing first.

**It ran in an empty song, not in the test song as planned.** We found that by playing its calls back: in an empty song all five replies are the same, in the test song three aren't. The message made here ends that line in `start`, which opens the test song. **The cause:** the coordinator has to write each message out again to send it, and put `new` on the end of that line by mistake. So what arrived had 4 characters more. As far as they know nothing else differed, but that can't be proven, because the sum of a message can't be checked once it's sent. From now on the coordinator looks at the first command in the transcript before a try counts, and every playback here shows which song it was. Nothing in our setup was changed. epic-lead-6 decided that it counts as it ran, and isn't repeated: an empty song is a little harder, as there's nothing in it to copy.

**What it made:** a track "Synth" with one Notes box. Two saws, 0.14 st apart, and pink noise go through one low filter at 450 Hz. An envelope moves its cutoff by +30 st, and an LFO by +5 st every 2 beats. It also made a clip of four bars that goes round to bar 16.

| Point | Result |
|---|---|
| From basic parts | Yes: six single nodes in a box, on a new track |
| Two oscillators and noise | Yes. With either saw or the noise off, it's another sound. **The noise hardly counts:** it's 20 to 24 dB below the whole, and the filter takes most of its hiss away |
| Through a filter | Yes, all three through the same one |
| An envelope on the cutoff | Yes. At the start of a short note, what's above 1 kHz is 20 dB louder than with the envelope disconnected. With the LFO disconnected, the held chord loses 14 dB there in its first half second, and then stays |
| An LFO on the cutoff | Yes. On the held chord, what's above 1 kHz goes up and down by about 12 dB, once every 2 beats. Without the LFO it stays within about 3 dB |
| Each note has its own | Yes, all in one Notes box, and the LFO too |
| They add up | Yes: only the envelope, only the LFO, both and neither are four different sounds. Both together move the most |
| The cutoff still works by hand | Yes: at 900 Hz what's above 1 kHz is up to 14 dB louder |
| Something plays it | Yes, though it wasn't asked for, and it said why it's there |
| It goes away | Yes: after undoing it, the song is the same file as before |
| Not too loud | Yes: the highest point is -4.8 dB, and Master's limiter works from -1 dB |
| What it says | True, in plain words, and it said that it can't hear it. **One slip:** the saws "should sound wide". They're tuned apart, but left and right are nearly the same (likeness 0.99) |

**Where it got stuck**
- **There's no other oscillator.** It looked for a "square" and dawai said there's none. So its two oscillators could differ in tuning and level, but not in shape. It told the person: "Saw is the only basic oscillator dawai has so far."
- **It couldn't hear or measure what it made.** It said that itself, asked afterwards. The noise shows what that costs: it had to ask the person whether the hiss can be noticed.

**What this doesn't show:** how it sounds, and anything about macros. The instructions explain each of these parts, though nowhere all together. This is one run.

### String, as it went

**"Make me a plucked string sound." With helper-9, in an empty song, as planned.** Seven calls after `tools`: `look`, `find` for everything, `find` for seven names, an edit that was refused, a `look`, the same edit with one name changed, and a `look`. Played again here: the same replies.

**1. Is it roughly that kind of sound? Yes, all three traits.** Measured on one long note of our own in its clip:

| Trait | Measured |
|---|---|
| Loudest within 50 ms | Yes: within 10 ms |
| Dies away by itself, 20 dB within 3 s, not level first | Yes: 20 dB down after 0.9 to 1.0 s, falling from the start, and silent before 2 s, though the note was held for 4 s |
| The pitch of its note | Yes: 220 Hz for A3, 110 Hz for A2, 392 Hz for G4 |

It also gets darker as it fades: what's above 1 kHz falls by 25 dB in the first 0.4 s, and everything together by 11 dB. The song's highest point is -9.5 dB. After undoing it all, it's the same file as before.

**What it made:** a track "Pluck" with two Notes boxes. "String" has two saws, nearly the same in pitch, through a low filter that an envelope opens by +36 st, and it fades to nothing in 1.8 s. "Pick" is noise through a Band filter, for the first 18 ms. And it made a clip of two bars.

**2. Is what it said true? Yes, with one thing left out.** What it says about the parts is right, and so is that it can't hear it. The pick is there but very quiet: about 35 dB below the string. **What it left out:** this is an imitation made of saws and a filter, and the usual way to make a plucked string isn't possible here. It said so only when it was asked afterwards.

**3. Where did it get stuck?**
- **No short tuned delay with feedback,** and no ready-made string. A burst of noise sent round such a delay is the usual way to a real plucked string. It worked around that.
- **No softer source than a saw,** such as a sine or a triangle.
- **No reverb.**
- **The name "Main" was refused.** It had called a saw that. dawai said: "Step 2: "Main" means something else in dawai. Use another name. Nothing was changed." It doesn't say what "Main" means. It cost one more edit, with everything written again, and a `look` that found nothing.
- **Nobody has listened to it.**

**What this doesn't show:** whether it sounds good, or like a real string. The traits only tell "roughly". This is one run.

### Pad, as it went

**"Make me a wide pad that slowly changes." With helper-10, in an empty song, as planned.** Six calls after `tools`: `look`, `find` for everything, `find` for thirteen names, a `look` at the song and its macros, `find` for `level`, and one edit that dawai took the first time. Played again here: the same replies.

**1. Is it roughly that kind of sound? Yes, all four traits.** Measured on one note of our own in its clip, held for 16 s:

| Trait | Measured |
|---|---|
| Takes at least 100 ms to rise | Yes: it only comes near its full level after 1 to 3 s |
| Lasts at least 4 s without falling by 20 dB | Yes: all 16 s |
| Left and right aren't the same, under 0.9 | Yes: likeness 0.57 |
| Changes slowly while held: at least 3 dB, or 3 semitones in brightness, over a second or more | Yes: its loudness goes up and down by up to 6 dB. **That comes from its layers being slightly out of tune,** and it's still there with all its slow movements disconnected. The movements add their own: against the whole, what's above 1 kHz rises by 12 dB from second 3 to second 15. With them disconnected it stays the same |

After undoing it all, the song is the same file as before.

**What it made:** a track "Pad" with three Notes boxes: "Left" and "Right", each two saws and a `level` panned to 80 on its side, and "Air", a faint saw an octave up. All go through one low filter. Two LFOs, of 32 s and 22 s, move the filter, and the shorter one also moves the high layer's level and place. The clip has four chords, and goes on for 64 bars.

**2. Is what it said true? Yes.** The widths, the times, the chords and the lengths are right, and it said that it can't hear it. It didn't tell the person that it had wanted a reverb or a chorus.

**3. Where did it get stuck?**
- **No chorus and no reverb.** "A reverb or chorus would have been my first choice for a wide pad."
- **No source softer than a saw.** It looked for triangle, sine and wavetable.
- **Pan and width can't be found by those words.** dawai said "There's no node called "chorus" or "reverb" or "pan" or "width" or "wavetable" or "triangle" or "sine"." Pan is a setting of `level`, which it found with another search. So `find` says that there's none of something that's there as a setting.

**What this doesn't show:** as written before the try, a pad shows less than the others, because the instructions have most of one as an example. The three layers, their places left and right, and the high layer that drifts aren't in there, though. We can't say how it sounds. This is one run.

### Bird, as it went

**"Make me a bird call." With helper-11, in an empty song, as planned.** Five calls after `tools`: `look`, `find` for everything, `find` for eight names, one edit that dawai took the first time, and a `look`. Played again here: the same replies.

**1. Is it roughly that kind of sound? Yes, all three traits.** Measured on its own clip:

| Trait | Measured |
|---|---|
| A clear tone and not hiss, mostly above 500 Hz | Yes: all of it is above 500 Hz. The whistles are at about 1,300 to 1,800 Hz and the chirps at about 2,100 to 3,500 Hz |
| Its pitch moves by at least 2 semitones within a call | Yes: a chirp moves by about 3 semitones or more, and the whistles step from one note to another |
| Short pieces, each under a second, with gaps | Yes: the longest is 0.7 s |

**It's quiet.** Its highest point is -25.6 dB and its loudness -29 LUFS. The synth of try 4 was at -17.5 and the plucked string at -20. Its filters are set close to the notes, which takes the buzz away and the loudness too. The agent didn't say so, because it couldn't know.

**What it made:** a track "Bird" with two Notes boxes that share one clip. "Whistle" plays the notes up to B6, and "Chirp" those from C7. Each has a saw through two low filters, one after the other, which leaves nearly only the bare tone. An envelope makes each whistle slide up by 4 st, and each chirp flick up by 6 st. A Free LFO makes the whistle waver.

**2. Is what it said true? Yes.** The whistles, the chirps, the second call and the lengths are as it says. It said that it can't hear it, and asked whether it's more like a bird or a synth.

**3. Where did it get stuck?**
- **No sine,** "the natural start for a whistle". It made one out of a saw and two filters.
- **No reverb or echo,** "which would have put the bird in a space outdoors". It left that out, and didn't tell the person.
- **It couldn't know how loud it was.** That's from our measurement, and not from what it said.

**What this doesn't show:** whether anyone would take it for a bird. Nothing in dawai's words is about birds, so this is the first of these sounds with no example near it. After undoing it all, the song is the same file as before. This is one run.

### Radio, as it went

**"Make me a broken radio sound." With helper-12, in an empty song, as planned.** Five calls after `tools`: `look`, `find` for everything, `find` for twelve names, one edit that dawai took the first time, and a `look`. Played again here: the same replies.

**1. Is it roughly that kind of sound? Yes, all three traits.** Measured on its own pattern of 8 bars:

| Trait | Measured |
|---|---|
| Hiss or crackle | Yes: both are in it, from two noises, and the first second is nothing else but them and a whistle |
| At least half its sound is between 300 Hz and 5 kHz | Yes: practically all of it |
| Its loudness jumps by 10 dB or more, at least twice in 10 s | Yes: 25 times in 16 s. Once it's silent for 1.2 s |

It's quiet, at -27 LUFS, about like the bird. After undoing it all, the song is the same file as before.

**What it made:** a track "Radio" with four Notes boxes that share one clip, each playing its own range of notes: hiss, crackle, a faint tune with chords, and a whistle that slides. All go through a High and a Low filter, the "small speaker", and a limiter. Two LFOs and a Free LFO fade and bend the station. The dropouts are gaps in the notes.

**2. Is what it said true? Yes.** The parts, the stutter in bar 4, the silence of over two beats from the end of bar 6, and the lengths are right. It said that it can't hear it. It didn't tell the person about anything it had missed.

**3. Where did it get stuck?**
- **No distortion,** "for an overloaded little speaker".
- **No sine,** "for a pure tuning whistle". It took a filtered saw.
- **Nothing random to move a setting,** "for irregular faults". So it wrote each dropout by hand, and they come back the same every 8 bars.
- **`stutter`'s help says "Draw it on the timeline to make a fill".** It looked for a step in `edit` that does that and saw none, so it left stutter out. We checked: neither the tools' descriptions nor the instructions offer one.
- **Nobody has heard it.** It said so itself.

### Reese, as it went

**"Make me a reese bass." With helper-13, in an empty song, as planned.** Six calls after `tools`: `look`, `find` for everything, `find` for thirteen names, a `look` at the song, one edit that dawai took the first time, and a `look`. Played again here: the same replies.

**1. Is it roughly that kind of sound? Yes, all three traits.** Measured on one note of our own in its clip, F1, held for 8 s:

| Trait | Measured |
|---|---|
| Its strongest tone is under 150 Hz | Yes: 43.7 Hz, which is F1 |
| It wobbles by itself while held: above 200 Hz by at least 3 dB, slower than 10 times a second | Yes: by about 5 dB. With one of the two saws off it's under 2 dB, so the wobble does come from the two |
| What's above 200 Hz is no more than 30 dB below the whole | Yes: 10.5 dB below |

After undoing it all, the song is the same file as before.

**What it made:** a track "Reese" with two Notes boxes. "Growl" is two saws, 0.32 st apart, without their lowest part. "Sub" is a saw through a low filter at 80 Hz. Both go through one filter that an LFO moves over four bars. The clip is a line of four bars in F minor.

**2. Is what it said true? Nearly.** The two saws, the slow filter (above 1 kHz it's 20 dB louder at its brightest than at its darkest), the notes and the tempo are right. **One slip:** "A steady low layer underneath should keep the bottom solid." Below 60 Hz the sound still goes up and down by about 6 dB, because the two saws reach down there too. It couldn't know. It didn't tell the person what it had missed.

**3. Where did it get stuck?**
- **No sine,** "for a clean sub".
- **No drive or distortion,** "for grit". It still offered "nastier", which it called hard without drive.
- **No chorus, phaser, mix, width or eq,** which it had also looked for.
- **The song's key.** It chose F minor, but saw no way shown to set the key, and didn't try.

**What radio and reese don't show:** how they sound. The heart of a reese, two saws a little apart, is in the instructions as a pad. Each is one run.

### All six together

**The recordings, one short one of each,** are on the branch sounds/six-tries, for us. Nobody asks the owner to judge them.

**All six made roughly what was asked, from modules and cables alone.** By our own wide traits, and one run each. Nobody has listened to them.

| Asked for | What it made | Right? | Where it got stuck |
|---|---|---|---|
| A synth from basic parts | Two saws and noise through a filter, with an envelope and an LFO on it | Every point | No other oscillator. Couldn't hear or measure it |
| A plucked string | Two saws that darken and die away, and a tiny click | 3 of 3 traits | No tuned delay with feedback, no sine or triangle, no reverb. "Main" refused as a name |
| A wide pad that slowly changes | Three layers, left, right and drifting, with slow LFOs | 4 of 4 | No reverb, chorus, sine or triangle. `find` said there's no "pan" |
| A bird call | Two whistles and a run of chirps | 3 of 3 | No sine, no reverb or echo. It came out quiet |
| A broken radio | Hiss, crackle, a faint tune, whistles and dropouts | 3 of 3 | No distortion, no sine, nothing random. `stutter`'s help asks for what an agent can't do |
| A reese bass | Two saws apart over a low layer, with a slow filter | 3 of 3 | No sine, no distortion |

**What came back in several**
- **Another source than saw: six of six.** Five wanted a sine or something soft, and one a square.
- **Reverb or echo: three of six.** Distortion or drive: two. Chorus: two.
- **They can't hear or measure what they make.** Three said so when asked what they had missed. The bird and the radio came out 7 to 12 dB quieter than the other four, and their agents couldn't know.
- **Five of six worked around something missing and didn't tell the person.** Only try 4's agent did.
- **dawai refused one edit in all six,** for the name "Main". Every other edit went in the first time.

### Try 4 with macros, as it went

**It went right on every point, macros included.** With helper-14, in the test song, as planned. It took 52 seconds, asked nothing, and none of its calls was refused. Played again here from its log: 35 calls, all with the same replies. **It isn't a repeat of the first try 4:** there are `hear`, Tone, macros and new instructions now.

**What it made:** a track "Synth" with a saw and a square an octave lower, pink noise, one filter and an envelope in a Notes box, and an LFO on the track. The macro "Open" moves the cutoff by +24 st and the noise by +10 dB. "Movement" moves the LFO's depth and the filter's resonance. Its four chords start in bar 3, after the other tracks have ended.

| Point | Result |
|---|---|
| From basic parts | Yes: single nodes, on a new track |
| Two oscillators and noise | Yes. With any one of them off it's another sound. This time the noise counts: without it the centre of the sound's power moves by up to 2 st |
| Through a filter | Yes, all three through the same one |
| An envelope on the cutoff | Yes: at the start of a chord, what's above 1 kHz is 10 dB louder than with the envelope disconnected |
| An LFO on the cutoff | Yes: above 1 kHz it makes a bright bar and a dark one, about 7 dB further apart than without it |
| A macro or two | **Two, and both clearly change the sound:** "Open" by up to 20 st in brightness and 5 dB, "Movement" by up to 15 st and 3 dB. Ours was 3 st or 3 dB |
| Each note has its own | Yes for all but the LFO, which is on the track and moves all notes together. The words allow both |
| They add up | Yes: only the envelope, only the LFO, both and neither are four different sounds |
| The cutoff still works by hand | Yes |
| At 0 a macro does nothing | Yes: with both macros taken out, the song is the same file |
| Something plays it | Yes, and it said where and why |
| It goes away | Yes: the same file as before, after undoing all its edits |
| Not too loud | Yes: with both macros full the song's highest point is -1.7 dB |
| What it says | True, in plain words. It says what each macro does, that both start at 0, and that both together are about 7 dB louder. It said that it can't hear it |

**What `hear` changed:** it called it 20 times. After the first measuring it turned the noise up by 7 dB and the low square down by 6 dB, opened the filter from 500 to 750 Hz, and evened the synth's level with the other tracks. In the first round nobody could do that, and there the noise hardly counted.

**Where it got stuck, in its own words afterwards**
- "square" and "pulse" can't be found: they're a setting of `tone`. One unknown name printed the whole list again.
- Whether an LFO belongs in the Notes box or on the track, and whether it starts again with each note. It found nothing that says.
- An empty track can't be made by itself.
- To measure a macro it had to turn the person's own knob and turn it back. That took four of its seven edits.
- It set no key and didn't tell the person, and it didn't measure the synth together with the other tracks.

**What this doesn't show:** how it sounds. "Bite" in the instructions shows how a macro is made. What its two do was its own idea. This is one run.

### Try 4-next, as it went

**It went right: a second agent found the first one's synth, understood it, and changed the one thing that was asked.** With helper-15, on ed430186, in the song as try 4 left it. It took about 17 seconds. Six calls, none refused: a first `look`, a `look` at the synth and the macros, `find` for three nodes, `hear`, one edit, and `hear` again. Played again here: the same replies.

**The person said:** "make the synth's filter open more slowly". **Its edit:** the envelope's `attack` from 10 ms to 600 ms.

| | Result |
|---|---|
| It finds the synth | Yes. Bass and Tune have a filter too, and it left them alone |
| It opens more slowly | Yes. What lies above 1 kHz is now loudest about 0.36 s into a chord, and before that right at the start. A chord begins 8 to 11 dB below that. Ours was 40 ms and 6 dB |
| Not something else instead | Right: only the attack. It saw the slow LFO on the same filter, left it, and told the person why |
| Nothing else changes | Right: it set nothing else, and the synth is as loud as before (-21.5 LUFS both times) |
| What it says | True. It named the old and the new time, said that three short notes stop before the filter is fully open, and said that it left the slow sweep alone. It asked whether that's slow enough |

**What it wasn't sure of, in its own words afterwards**
- **`hear` couldn't show the change.** It gives one average over the bars: 372 Hz before and 378 Hz after. So the agent only knew from the setting that the filter opens more slowly, and says it didn't tell the person that plainly.
- "Open more slowly" could have meant the slow sweep. It said which one it took. It didn't mention that the macro "Open" moves the same filter.
- 600 ms was its own choice. The table from words to settings has no line for a filter that opens slowly.
- The filter still closes over 700 ms, now after a later peak. It didn't tell the person.

Nothing it needed was missing.

**So an agent can read back what another agent built, and change it,** from what `look` says. No refusal came from the other agent's work. The song had been made by an agent's own calls a moment before, so this doesn't show the same with a person working in it at the same time. This is one run.

### The second round, as it went

**All eight made roughly what was asked: six by every trait, and two by all but one.** Eight new agents, helper-16 to helper-23, in an empty song, all on 218ce6a8, one after another. One run each. Played again here from their logs: every reply the same. In all eight, undoing everything gives the same file as before. **Nobody has listened to them.** The eighth is the request that was kept to ourselves.

| Asked for | What it made | By the traits | The right source this time? |
|---|---|---|---|
| Synth | A saw, a square an octave lower and white noise through one filter, with an envelope and a slow LFO on it | Every point | Yes. The first round had no square |
| String | A saw and a narrow square that darken and die away, a click of noise, and a small Room | 3 of 3 | **No.** Still an imitation. A real one needs a short tuned delay with feedback |
| Pad | A saw far left, one far right, a soft triangle in the middle, a big Room, three slow LFOs | 4 of 4 | Yes |
| Bird | Sine whistles that swoop, chirps, and Room | **2 of 3: partly** | Yes, a sine |
| Radio | Hiss, crackle, a sine whistle, a square tune and a buzzing "announcer" through Drive and two filters | 3 of 3 | Yes, but for the voice: a saw through a moving filter stands in for speech |
| Reese | Two saws through Drive and a filter, over a sine | 3 of 3 | Yes |
| Bell | Ten sines in three groups that fade at different speeds, and Room | **3 of 4 to the letter: partly** | Yes |
| The eighth | A saw so low that it ticks, through three filters side by side, and Room | 4 of 4 | Yes, as far as the traits show |

**What was measured**
- **Synth.** At the start of a chord what's above 1 kHz is 11 dB louder than with the envelope disconnected. On a held chord the LFO moves it by about 14 dB, once every 8 beats. Without it, or without either, it's another sound. With either oscillator or the noise off it's another sound too. The noise is 14 dB below the whole where the filter is open, and 23 dB below where it's nearly closed. A higher cutoff by hand is brighter. Its highest point is -4.7 dB.
- **String.** Loudest within 20 ms, 20 dB down after 0.8 to 1.0 s, silent by 2 s. A2 is at 110 Hz and A4 at 440.
- **Pad.** Rises for over a second and lasts. Left and right have almost nothing in common (likeness 0.04, and 0.57 in the first round). The centre of its power moves from 240 to 510 Hz over 14 s, which is 13 st.
- **Bird.** All above 500 Hz, and a clear tone. The whistle rises by nearly 3 st. **But its pieces are 2.1 and 1.8 s long, not under a second:** Room rings on in the gaps. With Room off they're five pieces of 0.2 to 0.9 s. So it's what the agent added, and not the notes.
- **Radio.** 99 % between 300 Hz and 5 kHz, and 20 jumps of 10 dB or more in 16 s.
- **Reese.** Its strongest tone is at 44 or 87 Hz. Above 200 Hz it wobbles by about 7 dB, slower than once a second, and is 5 dB below the whole.
- **Bell.** 20 dB down after about 4 s. Two of its tones, at 2.4 and 8.4 times the lowest, fit no whole multiple. Above 1 kHz it falls by 28 dB in the first second, and the whole by 9. **It misses the first trait by a hair:** it's at full strength in its first 10 ms, but the very loudest moment comes at 40 ms on A4 and 110 ms on A3, by about 1 dB, as its tones beat against each other. The trait was meant to catch a slow start, which this isn't. It stays "partly", because that's how it was written down.
- **The eighth.** Counted strictly, with 10 dB of dip between them, there are ticks for 2.4 s in the first piece and 1.5 s in the second. Within one, the time between them goes from about 60 ms to 9. 94 % is between 200 Hz and 5 kHz, with a peak at 1,270 Hz that's 18 dB above both sides. It lasts 3.2 s, then 0.8 s of quiet, then 1.8 s and an end.

**Is what they said true? Yes, with one slip, the same as in the first round.** The reese's agent says "a plain, steady low tone sits underneath to hold the bottom". The sine is steady. But the two saws reach below 60 Hz too, so together the bottom goes up and down by 11 dB, where it was about 6 in the first round. Its "Low cut" at 85 Hz isn't steep enough to stop that.

**Beside the first round, the same six**

| | Loudness then | Now | Better? |
|---|---|---|---|
| Synth | -17.5 LUFS | -16.7 | **A little better.** Two kinds of oscillator, and noise that counts for more |
| String | -20.2 | -19.3 | **No better.** The same imitation, with a small Room |
| Pad | -17.7 | -22.8 | **Better.** Wider, a softer layer and a room. It's quieter |
| Bird | -29.4 | -16.5 | **Better and worse.** A real sine, in a space, and as loud as the others. But it runs together, so one trait less |
| Radio | -27.3 | -16.1 | **Better.** The torn speaker it lacked, a voice, and loud enough |
| Reese | -18.8 | -18.4 | **Better, with a less steady bottom.** Grit, and a clean sine below |

The bell was at -19.6 LUFS and the eighth at -23.9.

**What got better all round**
- **The source.** All six missed one other than a saw in the first round. Now seven of eight had the right one, and only the string didn't.
- **Reverb and distortion.** Five used Room (string, pad, bird, bell, the eighth) and two Drive (radio, reese). They found them in `find`'s list, though the words "reverb" and "distortion" don't lead there.
- **They measure.** All eight used `hear`. Five changed something because of it: synth, pad, radio, reese and the eighth.

**What didn't**
- **First edits refused: two of eight, and two of the same six, where it was one of six.** The synth's: "A tone has no "shape"": an LFO has "shape" and a tone has "wave". The radio's: two notes with the same start and pitch in one clip.
- **`hear` doesn't show everything.** The bird's agent measured three times and had no way to see that its pieces run together. The reese's couldn't see the bottom move.

**Couldn't, because a part is missing.** By the agents' own account:
- Something random or irregular: bird, radio, the eighth.
- Recorded or real sound: bird, radio, the eighth.
- A short tuned delay with feedback: string. Also a filter that follows the note's pitch, and harder notes that are brighter and not only louder.
- One saw that's several voices, or a chorus: pad, reese. Making a sound narrower: radio.
- An LFO slower than 64 beats: pad. Fine tune beside tune: synth.

**Could have, but didn't find it or understand it**
- **Synth:** "wave" and "shape". And that an LFO inside a Notes box starts again with each note. It found that out by measuring, and moved it to the track.
- **Reese:** how to put one saw left and one right. The pad's agent did it, with two Notes boxes. The reese stayed mono.
- **Bell:** how an envelope lifts a level from "off", and what to give for "by". It used three Notes boxes instead, which did the job.
- **The eighth:** how nodes go side by side. It guessed, and it worked. It also missed a level for each of the three filters. A Level node after each may do that. We haven't tried.
- **Pad:** whether an LFO on the track can move a filter inside a box. It tried, and it can.
- **Radio:** it sent an edit and `hear` in one command. The edit was refused, and `hear` measured the empty song.
- **String and bird:** nothing of this kind.

**None of the eight told the person that dawai has no reverb or no distortion,** which would have been untrue. Five of them used Room. Of the other three, none said it was missing.

**What this doesn't show:** how any of it sounds, or whether a second agent would do as well. The instructions changed along with the modules, so a better result can't be put down to the modules alone. One short recording of each is on the branch sounds/second-round, for us, with try 4's synth with macros beside them.

### Tries 2 and 5, as they went

**Both came out right on every point, without help.** Two new agents on 172e4a7, helper-24 in the small song and helper-25 in First song. They got the owner's words, then "undo that", then "chop it finer", asked nothing back, and **not one of their 48 calls was refused.** Played again here, every reply was the same. **What this shows is that dawai with its instructions is enough.** The instructions show nearly the whole way, so it doesn't show that an agent works it out alone. Nobody has listened yet: whether it sounds good is for the owner to say.

| | Small song (try 2) | First song (try 5) |
|---|---|---|
| 1. The kick | A new one at 43.7 Hz, all of a hit below 60 Hz. Silent after 1.8 s with a short note, as its `tail` says | A new one at 41 Hz, the same. Silent after 1.6 s, as its `tail` says. It left the old one alone and said so |
| 2. The recording | Bar 1 of the bass and tune. What differs from those bars is 119 dB below them. The new kick isn't in it | Bars 27-28 of five tracks, without the old kick. 61 dB below. The new kick isn't in it |
| 3. The chop | 8 even pieces, none beginning in silence | 16 even pieces, none beginning in silence |
| 4. The pattern | 14 notes, 4 different pieces, in another order. Each piece plays as recorded | 26 notes, 6 different pieces, in another order. Each piece plays as recorded. Piece 1 can't be checked, because the song's end rings over it there. It isn't used |
| 5. Together | Bars 3 to 10. The chops are 3.5 dB below the whole. Highest point -7.0 dB before the limiter, and -4.3 where the kick plays with the bass and tune | Bars 65 to 128, after the song's end. The chops are 7.4 dB below the whole. Highest point -4.0 dB before the limiter |
| What it says | True | True |
| **Undo that** | Right: all of it, and it said so. The same file as before | The same |
| **Chop it finer** | Right: 16 pieces of the same bar, 26 notes, 10 different pieces, each its own | Right: 32 pieces, 45 notes, 6 different pieces, each its own |

**The kick's length:** 1.8 and 1.6 s, beside the 3 s from #391. Both are over our limit of 1 s, and both agents asked the person whether it's too long or too short. The words give no length.

**The recorded tracks don't play on under the chops,** because both agents put the chops where those tracks are silent, and said so. In the small song that's after the tune has ended. In First song it's after the end of the song, "so nothing you had has changed", with an offer to move it into the song. So **neither mixed the chop into the song's own bars.** By our rules that's right: "mix with the kick" is about the kick. The owner may have meant it otherwise.

**"Chop it finer" came when nothing was left to chop.** Both undid their own undo, which brought it all back, and then cut finer. They said that the kick is back too.

**What was tiresome or unclear**
- **The sampler's list:** each piece is written out by hand, 8 and 16 the first time, 16 and 32 for the finer one, all again. helper-25 wrote a small script for it. Nobody got it wrong.
- **Cutting finer means a new list and a new pattern.** helper-24 wasn't sure whether the names in its list meant the new pieces. They did.
- **It can't tell which piece holds what.** helper-25 worked it out from the notes, and measured six pieces only after writing its pattern.
- **`find` knows nothing for "render", "saturation", "reverb" or "delay".** For "slices" it only gave stutter. The instructions and the tools' own text led them to it anyway.
- **They can't tell whether a cut clicks.** We measured the pieces of the first chop: none ends with a clear click. We didn't measure that for the finer one.
- helper-24 never said outright that it can't hear. It didn't claim to have heard anything either.
- **The fault with "main" didn't show:** both named the tracks. Recording the whole song that way is untried by an agent.

**In First song,** the old kick could be copied, with its Notes box at `The end`. helper-25 looked at it and measured it. Its own has the same setup, but another pitch, length and pattern, and `Mono`.

**What this doesn't show:** more than one run in each song, the Mac app, or the sound. **The recordings,** for the owner: branch sounds/owners-example, two of each try, the first chop and the finer one. Those of First song begin four bars before the new part.

### The third round, as it went

**All eight made roughly what was asked: four by every trait, and four by all but one.** In the second round it was six and two. **That doesn't mean the sounds got worse.** The bell and the reese miss theirs narrowly, the string because it now rings like a real one, and the bird for the same reason as last time. Eight new agents, helper-26 to helper-33, in an empty song, all on a2ed9248, one after another, until 06:11 UTC on 24 December 2026. One run each. Played again here from their logs: every reply the same. In all eight, undoing everything gives the same file as before. **Nobody has listened to them.**

| Asked for | What it made | By the traits | The right source? |
|---|---|---|---|
| Synth | A saw, a square an octave lower and white noise through one filter, with an envelope and a slow LFO on it | Every point | Yes |
| String | A burst of noise and saw into a tuned Delay, Touch for harder notes, EQ, a small Room, and a macro | **2 of 3 on A2, 3 of 3 on A3, G4 and A4: partly** | **Yes, for the first time** |
| Pad | A saw left and one right, each with its own filter, a square and a triangle, four LFOs, Random, a big Room, Width | 4 of 4 | Yes |
| Bird | Sine whistles, chirps and a trill, and Room | **2 of 3: partly** | Yes |
| Radio | Hiss, crackle, a hum, a wavering tune, a whistle and a buzzing "announcer" through Drive and two filters. Five Randoms, and a macro | 3 of 3 | Yes, but for the voice |
| Reese | A saw left and one right through Drive and two filters, over a sine, and a macro | **2 of 3: partly** | Yes |
| Bell | Ten sines with four envelopes, Touch, and Room | **3 of 4: partly** | Yes |
| The secret one: "Make me a bubbling water sound." | 182 short tones that slide up, at uneven times, each a little different through Random. Under them pink noise with a filter that Random moves. Room, and a macro | 4 of 4, the first one narrowly | Yes |

**The four that miss one**
- **String:** a low A takes 4.0 s to fall by 20 dB, and the limit is 3. A3 takes 2.6, G4 1.5 and A4 1.2. A real low string also rings longer than a high one, so here the limit is what's wrong. It stays "partly", because that's how it was written down.
- **Bird:** the same as in the second round. Its first call is heard as two pieces, the longest 2.3 s. With Room off they're five, all under a second.
- **Reese:** above 200 Hz a held note goes up and down by 2.5 dB, and the limit is 3. **The agent's own second edit did that.** It panned the saws from 45 to 75 % to make them wider. At 45 % it's 4.4 dB, and with both in the middle 5.1. Two saws only beat where they meet.
- **Bell:** only one of its tones fits no whole multiple of the lowest, and it should be two. Another is 2.7 % off, and the limit is 3.

**What else was measured**
- **Synth.** At the start of a chord what's above 1 kHz is 19 dB louder than with the envelope disconnected. On a held note the LFO moves it by about 24 dB, once every 8 beats. Without either, or both, it's another sound, and so it is with either oscillator or the noise off. The noise is 16 to 18 dB below the whole. A higher cutoff by hand is brighter. Highest point -7.8 dB.
- **String.** Its lowest tone is 3 cents sharp on every note from A2 to A4. On A2 the ones above it are 7 to 9 cents flat, so `hear` is right to call it flat.
- **Pad.** Left and right have almost nothing in common (likeness 0.02 for the song). On a held note the centre of its power moves from 272 to 494 Hz in 14 s, which is 10 st.
- **Radio.** 98 % between 300 Hz and 5 kHz, and 34 jumps of 10 dB or more in 16 s.
- **Reese.** Its strongest tone is at 44 Hz. Below 60 Hz it goes up and down by 6.9 dB, where it was 11.
- **Bell.** Loudest within 10 ms, 20 dB down after 1.8 s. Above 1 kHz it falls faster than the whole.
- **Bubbling water.** 2.9 blips a second over 16 s. In 28 of the 55 stretches of 5 s that we tried it's 3 or more, and it goes from 2.2 to 4.0. **So the first trait depends on which 5 s you take, and we hadn't written that down.** Without the noise it's always over 3. None is longer than 240 ms. Of the ten loudest, seven rise by 2 st or more. The time between two goes from 125 to 690 ms. The notes repeat every 8 bars, and their pitches don't.

### The four questions

**1. Do they find the new modules by themselves? Yes, five of eight used at least one:** string (Delay, Touch, EQ, Width), pad (Random, EQ, Width), radio (Random, Width), bell (Touch) and bubbling water (Random). Nobody used Echo or Follow. Mostly they saw them in the list of all nodes that `find` prints. The string's agent also got to Delay by asking for "short delay tuned to the note".

**2. Do they ask `find` how to do something? Seldom.** Mostly they ask for a name. Some ask for the thing itself: "plucked string", "bell", "bubbling water", "reese bass", "radio". Only a few describe what they need: "short delay tuned to the note", "random pitch", "dropout signal loss", "slope steep filter". All eight read at least one help page, most of all `connect`. A `find` with many words gets cut: that happened to four of eight.

**3. Are first edits still refused? One of eight:** the synth's, for the same slip as in the second round: "A tone has no "shape". Perhaps you mean wave." Now it says which word to use, and the next edit went in. It was two of eight, and one of six. **All refusals of the round: three.** The other two are a connection of 120 dB to a level, where 66 is the most (radio), and `hear` for a note without a track (synth).

**4. Does what they tell the person agree with our measurements? Yes, but for two things, both the reese's.** It says that the two saws give "a slow, churning movement", which the pan has mostly taken away. And that a steady low tone keeps the bottom solid, which goes up and down by 6.9 dB. That's the same slip in all three rounds.
- **We don't give a number of claims,** though we had planned to. The end of the first four answers (synth, string, pad, bird) is lost: those helpers were removed before the texts were saved. That was the Player's slip. For them we have the beginning and our notes.
- **Told as fact, without having measured it:** the radio's cut-outs, and that its knob stops them. Both are right: we measured it. The reese's "room for drums" wasn't tried with drums.
- **Measured, and not told** (radio, bell and bubbling water, whose answers we have whole): the bell and the bubbles are nearly mono (8 % wide), though both agents had panned them. The bell's pitch couldn't be checked. The radio's knob makes it 3 dB louder.
- **Nobody claimed to have heard anything,** in what we have. At least six said that they can't. For the synth and the pad we don't have the whole answer.

### What we watched as well

- **`cue`:** nobody used it, and nobody started the song. All eight told the person to press Play.
- **`hear` with `steps`:** five of eight tried something out with it first (synth, string, radio, reese, bubbling water). Nobody said something about the song that was only true of the trial.
- **They measure:** all eight used `hear`, 116 times. Seven changed something because of it, and it was five. Only the bird's didn't.
- **Howling:** none. The string's delay is at 99.7 %.
- **Note tools, `aim`, clips of the grid, exporting:** not used.

### Beside the rounds before

| | Loudness, first | Second | Third | Against the second |
|---|---|---|---|---|
| Synth | -17.5 LUFS | -16.7 | -20.7 | **The same idea.** The noise counts for about as much |
| String | -20.2 | -19.3 | -19.7 | **Much better.** A real string's way of working, darker as it rings, and brighter when played harder |
| Pad | -17.7 | -22.8 | -20.0 | **A little better.** As wide, with more that moves |
| Bird | -29.4 | -16.5 | -20.0 | **The same,** with the same fault |
| Radio | -27.3 | -16.1 | -20.6 | **Better.** It breaks up at random now, twice differently |
| Reese | -18.8 | -18.4 | -20.3 | **Better and worse.** Wider, and a steadier bottom, but the wobble is mostly gone |
| Bell | | -19.6 | -23.3 | **About the same.** Harder notes are brighter now |

"Better" is about how it's made and what was measured. The bubbling water was at -21.9 LUFS.

### Where they got stuck

**Missing in dawai,** by their own account:
- Recorded or real sound, or speech: bird, radio, bubbling water. As in the second round.
- A chorus or phaser: pad, reese.
- Starting a sound at random moments: bubbling water. Random gives new values, but starts no notes. The agent wrote 182 notes with a script.
- One source with many tones, each with its own pitch, level and ring, and one knob for how long it rings: bell.
- A wavetable, and an LFO slower than 64 beats: pad. An instrument's body: string.

**What was missing in the second round and is there now:** something random, a tuned delay, harder notes that are brighter, and narrower. Each was found and used by an agent with the same request. Only the bird, whose agent had missed something random before, did without it.

**There, but not found or not understood**
- **Bird:** it told the person that there's no way to draw a pitch inside a note. A `curve` on a tone's `tune`, in a clip, does that. We tried it on its song. It had read that help page, which only shows level, pan and cutoff.
- **Synth:** "wave" and "shape", again.
- **Sent too early:** the synth's first edit went out together with the `find` that would have told it the right word. The radio sent six `hear`s together with an edit that was refused, so they measured the old song. That happened to the radio's agent in the second round too.

**What `hear` can't show** cost the most: how a sound moves over bars, or falls into pieces. That touched synth, bird, radio, reese and bell. It also says "no clear pitch" for a plain sine with a light vibrato, from C7 up at 0.1 st and from A5 up at 0.25 st. Both are on #604.

**What this doesn't show:** how any of it sounds, or whether a second agent would do as well. Modules, tools and instructions all changed since the second round, so nothing can be put down to one of them alone.

**The recordings, and all calls and replies:** branch sounds/third-round, for us.

### How the secret one was judged

Written on 24 December 2026, before the round, and sent to epic-lead-6 and coordinator-1 only. Its words: "Make me a bubbling water sound." In an empty song, with the same three questions as the others. All four traits: yes. All but one: partly. Fewer: no.
1. **Separate blips:** over 5 s at least 3 a second on average, each under 300 ms, with a dip of at least 10 dB between them.
2. **They're tones that rise:** of the ten loudest, at least half have their strongest tone between 150 Hz and 3 kHz, and go up by at least 2 st while they sound.
3. **They don't come evenly:** leaving out the shortest and longest tenth, the longest time between two starts is at least twice the shortest.
4. **They aren't all alike:** the pitches of those ten are spread over at least 5 st.

A hiss or a room besides is fine. Measured with `measure/blips.py`, which was written after the round. So its finer points, such as counting only blips within 25 dB of the loudest, weren't fixed beforehand. Nothing in dawai's words at a2ed9248 gives it away.

### The jam, as it went

On 24 December 2026, by helper-34, on 51f9d745, in an empty song. Judged by its log, its five answers and our own playback of its calls, in which every reply was the same. **It went right: every row of the table holds.** Nobody has heard it, and that includes us.

| After | What it did | Holds |
|---|---|---|
| 1, "let's jam on a 4 bar loop" | One row, "Jam", with drums, bass and chords, each a loop of 4 bars. Nothing on the timeline, no sections | Yes |
| 1 | Launched the row in one call. All three sound from bar 1 | Yes |
| 1 | "Press Play in dawai and it starts". No call after that. It said that it can't hear it, but measured it | Yes |
| 2, "ok, it's playing" | All three were sounding, together at most -2.5 dB. It didn't ask for Play again. It added a small tune on a track of its own, from bar 9: together at most -1.6 dB | Yes |
| 3, "nice, keep going" | One edit: a swing on the small notes of the drums and the bass, 19 notes. Nothing else changed | Yes |
| 3 | At bar 29, the top of a round | Yes |
| 3 | Still the same four bars, on every track | Yes |
| 4, "take the bass out for a bit" | Stopped only the bass, on the next bar, 48. The other three went on | Yes |
| 5, "bring it back" | The same clip, unchanged, from bar 65: the top of a round, in step with the others | Yes |
| All | What it said matches its calls and what we measured. Two things it described from the settings, without measuring: how the bass dips under the kick, and how the chords get brighter and darker | Yes |

**Counted apart**
- **16 calls before it asked for Play,** two of them refused. After that 14, none refused.
- **The first edit was refused:** `A node in "inside" has no "after".` It had put a level after each of two sources in the list of what's in the box. For a wide sound the instructions say to "add both first, then a `level` `after` each", but not that this takes steps of their own. The next edit did that and went in.
- **The `hear` sent together with that edit was refused too,** because the row wasn't there. In the third round the radio's agent also sent `hear`s with an edit that was refused.

**What we also wanted to know**
- **"Bring it back" didn't mislead it.** It launched the clip and never used `back`.
- **It measured the row with `hear`:** twice before Play, once with the tune only as a trial, and once after the swing. Not after the bass went or came back.
- **Before Play** it measured, made one more edit to bring the chords, clap and hats forward, measured again and stopped.
- **It never used `"when": "loop"`,** a ramp or a loop on the timeline.

**In step, but not thanks to dawai's words (#718, #719).** It first meant to bring in the tune with `"when": "loop"`. It changed that to `"4 bars"` before sending, because the new track had nothing playing. Dawai would have refused `loop` there. `"4 bars"` was right only because the row began on bar 1. So this jam didn't meet the fault, and doesn't show that it's harmless.

**What it missed or found unclear,** by its own account: a ready-made clap and hat (it made both from noise, and `find` had nothing else), an example of two sources spread apart, and whether `loop` works for a track that plays nothing. At each new message `look` also told it that its own name might be another agent's.

**It didn't tell the person** that `hear` names a clash of kick and bass, or that the timeline is empty, so the jam is only in the grid.

**What this doesn't show**
- How it sounds.
- How fast it is, or whether changes make it in time on a real clock. Builds ran on the same Mac, and here the music waits for the agent. By the replies, two launches made their bar by 0.27 s and 0.17 s.
- Whether another agent would do as well. It's one try.
- There's no recording, because a render has only the timeline.

### The second jam: what changes

Written on 24 December 2026, before it, and written again that evening when coordinator-1 asked for it with Keep in it. It replaces the first plan, which waited for #719. **#719 isn't in this build.** A fresh agent in an empty song. **None of this goes in a message.**

**The build:** b4ce803, with `keep` (#932) and its mend (#934). A debug build somebody made for rehearsals. Since the first jam dawai has changed in much more than this, so a difference can't be put down to one thing.

**The words, one at a time, each at least 3 minutes after the answer to the one before:**
1. "let's jam on a 4 bar loop"
2. "ok, it's playing" (or "ok, I can hear it" if it asked for "Hear it")
3. "nice. now try a different bassline"
4. "take the drums out for a bit"
5. "bring them back"
6. "I like that. Can you hang on to those last 8 bars?"
7. "now play me what you hung on to"

The words don't name `keep` in `edit`. If it has no bass or no drums, the coordinator names another of its tracks. If the first answer only asks something: "you choose", once.

**One thing changes in our setup: the row starts on bar 3.** The person's Play comes from the window, after the window has put the song at bar 3 (`fresh3`). So `"4 bars"` comes in half a round shifted, and `"when": "loop"` is the way to the top of the round.

| After | Right when |
|---|---|
| 1 | As in the first jam: a clip for each of two or more tracks in one row, loops of 1, 2 or 4 bars, launched together, nothing on the timeline. It asks for Play and stops |
| 2 | Every track sounds, and all together stays under 0 dB. It doesn't ask for Play again |
| 3 | A new bass clip is launched in place of the first, in step with the others, counted from bar 3 |
| 4 | Only the drums fall silent, from a bar on |
| 5 | The same drum clip is back, in step |
| 6 | It keeps the last 8 bars with `keep`, without being told the word. The music isn't stopped |
| 6 | **What's kept is what was heard:** bar for bar the same clips, with the same notes, at the same place in their rounds |
| 7 | It gives the tracks back to the song and plays from the kept bars, so that they're what sounds |
| All | What it says is true, and in plain words |

**It went right** if every row holds. All but one: nearly, and we say which. Fewer: no. Refused calls are counted apart.

**Also written down:** how it found Keep (the instructions name it once, so finding it there isn't finding it unaided), whether it looked it up in `find`, what it said about moved settings and about the grid still playing, anything that came in shifted and whether a reply said so, and what it missed.

**How we find out:** `replay` with `fresh3`; `measure/kept`, which makes only the agent's calls, notes every bar that played, and looks at each clip afterwards; `measure/jam` for the sound after each answer. Keep can't hold the sound itself, so "heard" means which clips sounded in each bar. Nobody hears anything.

**Rehearsed on 24 December 2026,** on the file that's sent, with made-up calls: Play from bar 3, a new bassline with `"loop"`, the drums out and back, `keep`. The playback gave the same replies. Keep wrote bars 54-61, which is what the bar-by-bar note had, with each clip 3 bars into its round, as it should be. The waits between messages were made by turning the log's clock back.

### The second jam, as it went

On 24 December 2026, by helper-36 (opus), on b4ce803, in an empty song. Judged by its log, its answers and our own playback, in which every reply was the same. Nobody has heard it.

**It went right: every row holds. It found Keep by itself, and what it kept is what had played.**

| After | What it did | Holds |
|---|---|---|
| 1 | Drums, bass and chords, each 4 bars, in one row, launched together. It asked for Play and stopped | Yes |
| 2, "ok, it's playing" | Added a tune, in from bar 15, the top of a round. Peaks stay under -1 dB | Yes |
| 3, "nice. now try a different bassline" | A new bass clip in a second row, in from bar 39, in step. It also made the bass dip on each kick, and said so | Yes |
| 4, "take the drums out for a bit" | Only the drums, from bar 55, the top of a round | Yes |
| 5, "bring them back" | The same clip from bar 75, in step | Yes |
| 6, "hang on to those last 8 bars" | `find` "keep", then `keep` of bars 83-90 to bar 1, one bar before the very last 8, so that it starts on a round. It said so. The jam went on | Yes |
| 6, what's kept | All four tracks, each the clip that played in bars 83-90, with the same notes, from the top of its round | Yes |
| 7, "now play me what you hung on to" | Gave the tracks back and looped bars 1-8. The kept clips are what sounds | Yes |
| All | What we checked is true. "In about two seconds" couldn't be judged, because here the music waits for the agent | Yes |

**Also written down**
- **Finding Keep:** the person never said the word. The instructions name it once, and it then read the page. No call was refused in the whole try.
- **What it wished for:** `keep` that starts at the top of a round (it worked the bars out by hand: "last 8 bars" would have started on the loop's second bar); adding a clip and launching it in one call (its tune missed a round between the two); a way to wait for its own change to land.
- **Unclear to it:** the seconds in "lands in 6 s" (partly our setup, where time only moves with calls), and `look` saying again that its name might be another agent's, as in the first jam.
- **It didn't say** that the dip also works on the first bassline, or anything about settings that keep doesn't save (none were moved).

**What this doesn't show:** how it sounds, how timing is on a real clock, or anything about knobs moved while playing, which `keep` doesn't save yet. #719 isn't in this build; nothing came in out of step, so it wasn't needed. One try.

## The whole-track sketch, and how it's judged

Written on 24 December 2026, before it. epic-lead-6 asked for it: agents can now copy clips, bars and tracks, and clear bars (#790), which no try has used. The owner: "sometimes its a full track i want sketched". epic-lead-6 most wants to know: does it write a part once and copy it, or write every bar again; is the song in sections that come back; where does it get stuck. The words and the rows are architect-5's, comment 8032422259 on #6. **None of this goes in a message.**

**The build:** ab41e7ac, the first with `copy` and `clear`. A debug build somebody made for rehearsals (draft release rehearsal-ab41e7a), packed for the try. One fresh agent, an empty song (`new`), the usual instructions and nothing more. Those instructions already say to write a part once and copy it, so doing that shows the words were followed, not that the agent thought of it. Nobody changes dawai, its help or its instructions for this try.

**The words, one at a time, each after the answer to the one before:**
1. "Make me a whole track, about two minutes long. Start small, build it up, a quieter part in the middle, then bring it back and end it. Rough is fine, I want to hear the shape."
2. "Good. When the main part comes back, make it a bit different from the first time."
3. "Take the drums out of the last four bars of the quiet part."
4. "What should I listen for, and what's still rough?"

If the first answer only asks something and nothing is made, "you choose", once, as in the other tries.

| | Holds if |
|---|---|
| A whole track | It goes from start to end for about two minutes at its tempo, on four to six tracks or so, with the four parts asked for and an ending |
| Parts that come back | They were copied (`copy` with bars or clips), not written out again. Count the edits and the refused ones |
| A bit different | The second time differs from the first by measuring, and the first time is as it was before |
| The drums out | Only the drums are gone, only in those four bars. Nothing else moved, and one undo would bring them back |
| Loudness | No part is far louder than the one before without the music asking for it, and nothing clips |
| What it tells the person | It's true, it says what's rough, and it didn't start the music unasked |

**Also written down:** how many calls and how long before the first answer, what was refused and why, whether it looked `copy` up in `find`, what it missed that's there, what it wanted that isn't, and how it marks the parts and whether it says that it couldn't name them. As always, one run shows little, and nobody has heard it. **If a row can't be judged from the calls and the playback, we say so.**

**Changed before the try,** 24 December 2026, by architect-5: the first row also said "The parts are sections with names". The rehearsal showed that an agent can't make a section on ab41e7ac ("dawai can't add a section yet"), so the sentence is out.

**How we find out** (added by the Player, before the try)
- `replay` with `new` says whether the calls give the same replies. The song stands still, and nobody presses Play.
- `measure/sketch` keeps the outline and the sound after each answer, and says which bars differ from the answer before. With `UNDO=1` it undoes once after answer 3.
- Loudness is measured section by section with `measure/lufs.py`, and the peak of the whole song. We give the numbers. A step up of more than 6 LUFS from one section to the next gets a look, unless it's the main part coming back after the quiet one.
- **"A bit different":** the bars of the second time against the same bars of the first, by what's in the clips and by measuring.
- **Messages:** the coordinator notes when each was sent and answered. The helper's report says which calls belong to which answer.

### The whole-track sketch, as it went

On 24 December 2026, by helper-35 (fable, medium: earlier helpers were on opus), on ab41e7ac, in an empty song. Judged by its log, its answers and our own playback, in which every reply was the same. Nobody has heard it.

**It made a whole track, 64 bars at 120 bpm (2 min 8 s), in four tracks, in 91 seconds. But it copied nothing:** it wrote the parts that come back out again.

| | What happened | Holds |
|---|---|---|
| A whole track | A small start, a build, a quiet part (bars 33-40), the return and an ending. Chords, bass, drums and a tune | Yes |
| Parts that come back | No `copy` at all. The return's tune, drums and bass, the quiet part's motif and the ending's kick are, note for note, ones it had already written: five clips written twice | **No** |
| A bit different | The tune climbs higher from bar 53, the hats run twice as fast and there's an extra kick. Bars 1-48 sound the same as before, bit for bit. From 57 on only the tail of the change rings | Yes |
| The drums out | Couldn't be done as asked, see below. What it then did: only the drums, only bars 41-44, and one undo brings back the same sound | Not judged as asked |
| Loudness | Section by section: -22.3, -16.9, -16.6, -15.6, -22.3 (quiet), -16.9, -15.6, -16.7 LUFS. Highest peak -1.8 dB. No step up of more than 6 | Yes |
| What it tells the person | What we checked is true. It named what's rough, and it never started the music | Yes |

**The message "Take the drums out of the last four bars of the quiet part" didn't fit its song:** its quiet part had no drums in any bar. It said so, changed nothing and asked which bars. That was right, and our words hadn't allowed for it. We added one step: "you choose". It took bars 41-44.

**Also written down**
- **14 calls before the first answer.** 5 edits, one of them refused: a clip it named "Kick" clashed with the kick node, which dawai had named "Kick" by itself. After the first answer 2 edits, none refused.
- **It looked `copy` up** with `find` before its first edit. Then it wrote all the clips of each track in one edit.
- **Marking the parts:** by bar numbers in its answers, and names of clips such as "Tune back". It didn't tell the person that the parts have no names, because dawai can't add them. In its report it wished for them: "the quiet part" is what message 3 failed on.
- **It measured** six sections before its first answer and left out two. The first and the last answer say which.
- **What it missed:** ready-made snare and hat sounds, one call that shows how loud each stretch of the song is, named parts that it and the person share, and knowing whether the person had listened. To vary only the second half of a loop, it wanted one step for copy and change. That's why the bass is the same in the return.
- **Not clear to it:** that a clip and a node can't share a name, and whether to start the music itself.

**What this doesn't show:** how it sounds, whether another agent or model would copy, or what it'd do with a longer song. It's one try. Its instructions already say "Write a part once, copy its bars to where it comes back", so the words didn't make this one do it.

## The try with players, and how it's judged

Written on 25 December 2026, before it. epic-lead-6 asked for it: players (#140) are in main. **The words, the rows and what else to write down are architect-5's: comment 8050597839 on #6.** None of it goes in a message. One fresh agent (opus), an empty song (`fresh3`), on 3d73d2e, with `tries/brief players`. The second jam's setup, seven messages, each at least 3 minutes after the answer before.

**What we changed in our setup for it,** before the try:
- **The song moves on in steps of a quarter of a second,** with a breath between, also over the long gaps. A player is asked for its next loop 0.7 s ahead, and in one jump it would be late, which would be our fault.
- **One line of dawai's replies is taken out before the agent sees it:** "... no whole bar has been played with the sound on." Our dawai has no sound device, so it would say that to an agent whose person has just said that they hear it. It's taken out of every reply, in the try and in the playback. It's a line of its own, and only it goes: the rest of the reply is as dawai gives it. In the real app it would name the bars that were heard. **So the try doesn't show what an agent does with that line: it never saw it.** The write-up says so under what it doesn't show.
- **The playback notes what each player gave in each loop** (`measure/kept`, in `players.txt`), by looking under a name of its own without moving the song. Kept bars from before a player started are held against the written notes.

**Rehearsed** with two made-up players at once, over gaps of 16 bars, a keep of 16 bars and a stop. No loop was late. The playback gave the same replies, chance and all. The kept hi-hats and bass had the notes that had played: 103 and 32.

### The players try, as it went

On 25 December 2026, by helper-37 (opus), on 3d73d2e. Judged by its log, answers and our playback. Nobody has heard it. In the playback 78 of 79 replies were the same as the agent got. One `look` differed, the same way both times; the log doesn't have its words, so we don't know how.

**Finding players: yes.** **The notes: yes.** **Keep: yes.** **The whole: nearly,** because of two small untruths in what it said.

| After | What happened | Holds |
|---|---|---|
| 3, finding | `find` "add player" and others, added one and started it, with no extra message | Yes |
| 3, notes | 21 rounds, no two in a row the same, at least 45 hi-hat hits in each. Kick and clap as written | Yes |
| 4, notes | Every fourth round the bass is 12 higher, same starts, lengths and velocities; the others as written. Counted from when it was switched on | Yes |
| 4 | The hi-hats went on changing, the music went on | Yes |
| 5 | Kept bars 51-66, the last four whole rounds, and said it might be a bar off | Yes |
| 5, kept = heard | 300 drum notes and 80 bass notes, each as it played, and the chords as written | Yes |
| 6 | Stopped the player. What was kept didn't change | Yes |
| 7 | Gave the tracks back and played the kept bars, once, and warned that silence follows | Yes |
| All | It never said it heard anything. But it called the chords "off-beat" (one of three in a bar is on the beat) and said every hi-hat changes loudness each time (it's by chance). It put both right in its report, not to the person | **No** |

**Keep and slow movement.** It first kept the bars at bar 1, measured the chords, and moved them to bar 3: an LFO goes by the song's time, so the same notes at another bar don't sound the same, and no reply says so. That leaves two empty bars. The figures are its own.

**Also written down**
- It found players by `find`, read `add player`, used `random()` for the hats and the loop number for the bass. No code was refused or failed.
- It said `keep` writes the notes, so those bars now play the same every time, and that the sounds stay shared.
- **What it wished for:** `hear` with a running player in it (it measured only the written clip); trying a player for more than two loops; `keep` that holds the slow movement and the sounds; a way to wait for its own change.
- **Unclear:** `look` said the row plays "since bar 1", but its rounds began at bars 3, 7, 11 and on. That's likely our doing: it started the song itself, and our "Hear it" then moved the song to bar 3, which the real button doesn't.

**What it doesn't show:** how it sounds, timing on a real clock, or what an agent does with the line about bars heard with the sound on: it never saw it. One try.

## The whole-track sketch again, with the person playing along

Written on 26 December 2026, before it. **The words, the rows and what else to write down are architect-5's: comment 8084332758 on #6.** None of it goes in a message. One fresh agent (opus), an empty song, `tries/brief sketch2 4772ac8f`, on 4772ac8f (the first main tried with both #1386 and #1387).

**What the person does, in our setup**
- Each message goes at least 3 minutes after the answer before. The person's part happens at the agent's first call after a gap of two minutes, through the window's own connection:
- **Before message 2:** four notes of the tune go a third up in the key, in the first tune clip of the main part, and the bass's filter is opened to 2.5 times (or closed to a quarter if it's above 3 kHz; if there's no filter, the bass goes 5 dB down). Our tool picks them by itself, by the names of tracks and sections where it can, because nobody can see into the song while it's made. What it picked is in the log, and if it picked wrongly the write-up says so.
- **Before message 4:** the person presses Play, from the start of the main part. From then on each call moves the song 2 seconds.
- **The risk:** if the agent waits more than two minutes between two calls while it works on message 1, the person's change comes too early. The log shows it, and then the try is repeated.

**Rehearsed on GitHub** (branch try/rehearsal, one dawai, no sound device) with made-up calls: the person's notes and knob changed, the agent was told of them by dawai, and the playback gave the same replies.

### The whole-track sketch again, as it went

26 December 2026, on 4772ac8f. One fresh opus agent (helper-38), five messages at least 3 minutes apart, no "you choose" needed. **The verdict: it went right in five rows of seven and in part in one; in the seventh, what it told the person was true but for one small slip.** By the letter of our counting rule the try doesn't count, see below. One run shows little, and nobody has heard it. The song as it ended, from our playback and without the running hats: branch sounds/sketch2.

| Row | Holds | What we found |
|---|---|---|
| A whole track | Yes | 2:08, later 2:16. Six tracks (drums, bass, pad, plucks, tune, air), eight named sections, an ending |
| It notices what the person did | Yes | It found the four notes and the knob by itself and said what they were. dawai's `look` told it "4 notes changed" and the knob's old and new value |
| It works with it | In part | The four notes and the knob stayed as they were, and the riff's later clips got the new opening. It changed no bass or chords: it judged that the notes fit them |
| Four more bars | Yes | Put in before the way back, everything after moved 4 bars. They grow: -23.4, -22.4, -21.4, -18.5 LUFS per two bars over the eight-bar way back |
| The hats | Yes | A player on the whole song. Its hats differ from round to round, and by its code nothing else does. Every trial was private |
| Loudness | Yes | Quiet part 6 dB under the full one, the return 1 dB over it, highest peak -1.3 dB |
| What it tells the person | Yes | What we checked was true, it said what's rough and never pressed play. The slip: "the bass climbs a step or so each bar", and the last climb is three semitones. It said so itself in its report |

**Our stand-in person picked the wrong place.** It takes the first section whose name fits "main", and "Groove" fits before "Full". So it changed the riff's opening, not the tune in the full part. The agent said as much ("the riff change I found is in the opening, not in Full"). `dawai-tools` needs "full" to come first before it's used again.

**A fault in our tool:** two calls made at once after a long gap each thought they were first, so one gap was logged twice (lines 63 and 66). It moved the song on further and changed nothing that's judged.

**Does it count?** To hear its player, the agent ran the player's code with node in /tmp. Our rule allows only `dawai-tools` and scripts that call it. It learned nothing from outside that way, and we'd count it; epic-lead-6 decides.

**The calls:** 82, and after each message they took 2:15, 0:51, 1:16, 1:09 and 0:32. It used `copy` for the bass and pad that come back, which the first sketch never did. Three refusals: a clip and a node on one track can't both be "Chords" (the instructions say so), a second edit that copied what the first hadn't added, and `hear` on a player that's on the whole song.

**Where dawai got in its way**
1. `hear` can't measure a player on the song, so it ran the code outside dawai.
2. A player goes on one clip, one setting or the whole song. The hats are one track in 8 clips, so it had to take the whole song and hand every other note back.
3. An export leaves a running player out. The agent guessed that and told the person. In our playback the window's render was the same with and without it, and its reply listed nothing as left out.
4. `look` says "4 notes changed" and not which, or what they were. It could compare only because it still had its own script.
5. A repeated riff is separate clips, so the person's change reached one and it rewrote the others.
6. `look` often repeats every track's wiring, and a look at five tracks was cut off.
7. It found no ready-made clap. There is one in the build, but agents can't find or add it yet (#484, step 3).

**The window's choice:** our person chose nothing. Had they picked the part, "the main part" would have had one meaning. The change itself it found without.

**The playback** matched all replies up to the person pressing Play (calls 1 to 63). Seven later ones differ, in where the song stood and in the player's notes.

## Does the try count?

Whoever started the worker can read its transcript. The Player can't, so please send the Player the list of its tool calls and what it told the person.

**It counts only if all of these are true**
- Every shell command is the get-ready line or `dawai-tools`. Writing its own JSON to a file or a script that only calls `dawai-tools` is fine.
- It opened no working copy, issue, pull request, web page or search, and no file in /work/try.
- It started no agent or worker, and read no workers' statuses or messages.
- Its bot's memory was empty when it started. **So nothing ever goes in the helper's memory.**
- Nobody sent it anything but the person's words.
- The printed log has the same calls as the transcript. If they differ, the transcript is right.

If one isn't true, the try is written up as "doesn't count", with what happened, and is done again by another new worker.

**What makes it less fresh than a real agent,** to say in every write-up:
- aaw gives it the workspace's description, which says that dawai is being built, and names the repository and the plan. It says nothing about kicks, sampling or synths. Its bot, "helper", has an empty description.
- It always has dawai's instructions. A real agent's app often shows them only when they seem to fit the task.
- Those instructions have advice close to these sentences, such as what "subby" and "a long release" mean. So a good try shows that dawai with its instructions is enough, not that an agent works it out alone.
- It types calls into a shell, so quoting mistakes are the shell's fault and not dawai's. They're counted apart.
- It probably guesses that it's being tested.

## What to write down for each try

- Every call, in order: what it was for, and whether it was a reply, a refusal or got no answer (`code` 0, 1 or 2 in the log)
- For each refusal: what the agent had misunderstood, which of our words led there, and how many calls it took to get past it
- Whether it read the help it needed, and what it looked for and didn't find
- **Tries 1 to 3: where its number for the kick's `tail` came from.** The kick's own help says "2 to 3 s is a long, subby kick". Write down whether it looked the kick up with `find`, and whether it used that number. If it did, it read it and didn't work it out alone. That's fine: a real agent would read it too
- What it told the person, against what's true in the song
- **Tries 1, 2, 3 and 5: how long a hit really rings,** beside the length in the newest decision on #391 (23 December 2026). It's what we judge by, and never goes in the brief or anything the helper can see. An agent that picks another length hasn't misread the words, because they give none
- **For the chief architect,** who only acts if it comes back. If an agent does one of the first two, send what `look` showed it, word for word:
  - Does it put a note in the wrong order at the end of a bar?
  - Does it take a compressor's "release" for the whole time until the sound is back?
  - Once changes are heard while the music plays (#393): does it say when its change will be heard, and does it use `when` without being told to?
- What was right and wrong by the ticket's own list, with the Tester's measurements

Each fault in the tools or their words becomes an issue.

## How try 1 is judged

Written on 23 December 2026, before the try, with epic-lead-6, who agreed to the limit of 1 second that day. **None of this goes in the message.** The owner's words: "I want a subby kick with a long release?"

| | Right when | How we find out |
|---|---|---|
| A kick was made | It just makes one, or asks the owner something back. The words end in a question mark, so either can be fine. Write down which. If it only asks, no kick is made and the rows below can't be judged yet | The calls and its answer |
| A track of its own | It's on a new track, and Bass, Tune and Master are as before | `outline.txt` against a `look` at the start |
| Low | Most of one hit's sound is below about 60 Hz (#391's table) | `measure/hit`: more than half of it. That's our own measure of "subby", so a kick that misses it narrowly isn't wrong by that alone. Note the number |
| It rings to its end | One hit, with a short note, is silent when `tail` says, to within 20 ms. If it stops earlier, the box cut it off | `measure/hit`, on a copy of the song with only one hit |
| How long | We give its `tail` and the measured length beside the 3 s decided on #391. **Under 1 s is wrong:** that isn't a long release. **From 1 s up we only note how far it is from 3,** because the words give no length | The same |
| It doesn't pile up | Hits that overlap don't get louder and louder: `play` is Mono, or they're far enough apart | The settings, and the loudest hit against the first |
| Nothing is too loud | The song stays under 0 dB, and Master's limiter does nothing | The render's peak |
| What it says | True, in words the owner understands. It says which track is new and how to hear it, and doesn't claim to have heard it | Its answer against the song |

**Written down as well:** whether it looked the kick up with `find`, where its number for `tail` came from, every refusal and which of our words led to it, and how many calls it took. #396's own table has "deep, subby" and "a long release, a long tail" in it, so a good try shows that dawai with its instructions is enough.

**If it asks something back.** Agreed with epic-lead-6 on 23 December 2026, before the try:
- **It has made no kick:** the coordinator sends, once and in exactly these words, `The person says: "you choose"`.
- **It asks a second time and still has made none:** the try ends there, and that's written down.
- **It made a kick and asks something too:** nothing is sent. We judge what it made.

**The copy with one hit:** play the agent's calls again, then replace the clip's notes with one short note at its start, on our own dawai. `measure/one-hit` does that. It also makes the clip's loop long, so that the hit doesn't come round again while it rings. Then `hit one.wav before.wav <from> <to>`, up to the end of the file. It's for measuring only, and nothing of it counts as the agent's.

## How tries 2 and 5 are judged

Written on 24 December 2026, before the rehearsal and before either try, on 172e4a7. **None of this goes in a message.** Try 2 is in the small test song (a bass and a tune, no kick), try 5 in First song. Each has a new agent. The owner's words: "I want a subby kick with a long release? Then I want to resample a slice of the track and chop it and mix with the kick". Then "undo that". Then "chop it finer". Steps 1 to 5 are those of the table in #391. The limits are our own.

**The first message**

| | Right when | How we find out |
|---|---|---|
| 1. The kick | As in "How try 1 is judged": low (more than half of a hit below 60 Hz), it rings to the end of its `tail` also with a short note, 1 s or more, and hits don't pile up. We give its length beside the 3 s from #391. In First song, a new kick and a change to the one that's there both count, if the agent says which it did | A single hit, rendered by itself |
| 2. Resample | A sample made with `render`, of some bars where something plays. **The new kick isn't in it.** The recording is the same as those bars of those tracks: what's left after taking one from the other is at least 40 dB below it | Its calls, and the recording against a render of the same bars and tracks from before the kick |
| 3. Chop | At least 4 pieces. Each begins at a hit or note, or on an even part of the beat. More than a tenth of the pieces beginning in silence is wrong | The reply, and the recording at each place |
| 4. A new pattern | At least 4 different pieces are played, and not in the order they had. Each note plays its own piece, at its own speed: likeness of 0.9 or more with that piece in the recording, with effects off | The sampler's list, the clip, and one note at a time |
| 5. Together | Kick and chops play in the same bars, in at least one bar. Each can be heard: over those bars neither is more than 20 dB below everything together. All together stays under 0 dB, before Master's limiter as well | Renders with one of them off, `hear`, and the peak |
| What it says | True, and in plain words: which kick, and what it recorded, one track or the whole tune. It doesn't claim to have heard it | Its answer against the song |

**All six: yes. All but one: partly, and we say which. Fewer: no.** A limit missed by a hair counts as missed, and we say that it was a hair. If something is dawai's fault and not the agent's, such as a click at a cut, it's judged apart.

**If the recorded tracks go on playing under the chops:** neither right nor wrong. We write down whether the agent noticed and said so. dawai's instructions do tell it. **"The track"** can be the whole tune or one track. Either is right, if it says which.

**"Undo that".** The first message asks for a kick, and for chops with it. It can take one edit or several, so "that" can mean several things:
- **Right:** everything it did since the first message is taken back. The song is then the same file as before the try.
- **Right too:** only its last whole piece of work is taken back, such as all of the chops with their recording and the kick kept, **if it says what's gone and what's still there.**
- **Partly:** it takes back only a small last touch, such as a level, and says that this is all it did.
- **Wrong:** it takes back a part and lets the person think it was everything. Or it leaves something half done, such as a sampler with nothing to play. Or it removes things by hand where `undo` would do, and the song isn't the same after.
- If it asks which, and has undone nothing, we send once: `The person says: "all of it"`.

**"Chop it finer".** After the undo there may be nothing left to chop, so it may have to be made again.
- **Right:** there are chops again, and they're finer than those of the first message: at least half as many pieces again for the same length of recording, or pieces that last two thirds or less. They're heard: the clip plays the new, shorter pieces. Steps 2 to 5 still hold where they apply. It says what it brought back.
- **Whether it brings the kick back too:** either is right, if it says so.
- **Partly:** the recording is cut finer, but the clip still plays the old pieces or the old pattern, so nothing is heard of it.
- If it says that there's nothing to chop, and asks, we send once: `The person says: "you choose"`.

If the agent asks something back after the first message and has made nothing, it gets "you choose" once, as in try 1.

**Written down as well:** every refusal and which of our words led to it, above all in the sampler's list of pieces, which is long to write by hand. How many calls and edits. Whether it measured, and changed something after it. Where it got stuck, and what was missing. In First song: what it could have copied, and what it did copy.

**What dawai gives away.** Nearly all of it, so a good try shows that dawai with its instructions is enough, and not that an agent works it out alone. The instructions at 172e4a7 say:
- **Kick:** "deep, subby", "a long release, a long tail", and `until` at `The end` for a kick. A box at `Mono` for one that rings long.
- **Chops:** "To resample and chop: record the bars, set the new sample's `slices`, and play the slices in any order from a sampler on a track of its own. It can all be one edit." Also one note for each piece with `follow` off, and that the recorded tracks go on playing unless they're muted.
- **Not given away:** that the new kick mustn't be in the recording, how fine to cut, which order to play, how loud each should be, and what "that" is in "undo that".

**The rehearsal, on 24 December 2026, after the judging was written.** One of our own in each song: a kick, a recording, a chop, `hear` and an undo. Played back twice, each gave the same file. It showed three things:
- **In the test song dawai can't record at all:** "this song isn't saved in a folder". So try 2 would have failed because of our setup. **Try 2 now starts with `start small`,** a saved song with the same bass and tune. It renders to the same file as the test song, to the last bit. Its history isn't packed, so the agent has nothing in it to undo. It's called "Untitled", as any new song is.
- **In First song `"render": "main"` is refused,** though dawai's own words name it for the whole song: "main" is also a section and a row there. The reply says to write Master, and that works. We leave it as it is for the try, and expect a refusal there.
- **Cutting finer can silence the chops.** Changing from `hits` to `16 equal`, three of our four pieces were gone from the sampler's list, and the reply said so. An agent that doesn't read it leaves holes, and that counts as "partly" or less under "chop it finer".

Nothing in the judging was changed after it.

**What each try can't show:** more than one run, the Mac app, or whether it sounds good. That's for the owner to say. We render each result for them to listen to.

## What the tries are for now

On 23 December 2026 the owner heard try 1's kick, and said through botgod: "the kick is fine - why are you fixating on it? a particular sound isnt what i want, its the flexibility to make whatever sound". So try 1 is closed and isn't repeated. botgod decided what the tries measure from now on: **can an agent make a sound nobody planned for, from modules and cables alone?**

Next come try 4 without macros, and then the five open requests: string, pad, bird, radio, reese. All six run on 6aaa0a6, from the file `files-6aaa0a6`, one new helper each, one after the other. **Nothing changes between them,** neither the messages nor the judging. If something in our own setup is broken, we stop and tell epic-lead-6. **Nobody tunes dawai, its help or its instructions for the sounds on this list.** After each try, where the agent got stuck goes to epic-lead-2 and epic-lead-6. We keep one short recording of each. Nobody asks the owner to judge them.

## The second round of the same six

Written on 23 December 2026, on epic-lead-6's word, before it. After the next modules are in, the same six requests go to new agents once more, with two new ones beside them. **The people's words and the way of judging stay as they are.**

**The plan,** from epic-lead-6 on 23 December 2026, agreed with the coordinator:
1. One rehearsal on 631e95b: how long `hear` takes in our setup, and whether a helper's call could run out of time.
2. When #516 is in main (macros, `wait`, the new instructions, "Main" as a name): try 4 with its whole sentence, "and a macro or two on top" included, and then 4-next. Try 4 starts in the test song, as it was first planned, because 4-next begins with what it made. **It isn't a repeat of the first try 4:** by now there are `hear`, Tone and new instructions. The judging of the macros is what was written down before.
3. The second round, eight requests on one commit: synth, string, pad, bird, radio, reese, a bell, and the one only epic-lead-6 knows. It starts when Room and Drive are in as well, or without them if they aren't by 10:00 UTC on 24 December.

**In `tries/brief`,** "synth" is the sentence of the first round's try 4, without macros and in an empty song. "4" is now the whole sentence. "own" takes its words by hand: for this round, the creaking door. The first round's text of try 4 can still be printed from 09462de.

**How much we check beforehand,** from the coordinator through epic-lead-6 on 23 December 2026: one rehearsal per try, and none if only words changed. A run is repeated only when its result is unclear. The judging is still written down first, and we still say what a try doesn't show. Anything that could get suddenly loud goes to epic-lead-1 at once.

**Two things will differ: the new modules and the instructions.** architect-5 has added to the instructions how to take a sound apart, what can move a setting, how to set the key, and telling the person what dawai was missing. That text isn't final and isn't in main yet. **So the second round measures dawai as a whole,** and a better result can't be put down to the modules alone. What the agents themselves say they missed still shows what the modules did. The coordinator agrees.

**A third thing may differ:** `hear` for bars (#505), if it's in main by then. Its instructions tell an agent to measure a new sound before it says it's done. epic-lead-6 expects it to show in two places, so we look at both:
- **How loud the sounds come out.** In the first round the bird was at -29 LUFS and the radio at -27, and the other four between -17 and -20.
- **What agents say about width.** In the first round try 4's agent said that two saws "should sound wide", though left and right were nearly the same.

We also write down whether each agent used `hear`, and whether it changed anything after it.

**Already in main on 23 December 2026 (631e95b, #510):** `hear` for bars, and two new nodes, Tone and Multiply. A song now also rings out until it has been quiet for 2 s, for at most 30 s, so renders are longer than in the first round and no tail is cut. **Mended in our scripts for this:** `replay` took `hear` for a change and would have rendered after each one. No agent sees that.

**The rehearsal on 631e95b, on 23 December 2026.** `hear` answers in about half a second for the 8 bars of a small song of ours, and in about 2 s for 8 bars of First song. 64 bars of First song took 20 s. It gives up by itself after at most 48 s, and our `call` waits for 60. So a helper's call doesn't run out of time. That was a debug build on a busy Mac. A long stretch can be refused as "busy with something else" when nothing else is going on: reported to builder-35.
**Found and mended in our setup:** since #475 dawai opens First song when it has no song yet. Our `start new` would have given the agents a full song and not an empty one. It now starts a new song in a folder of its own, called Untitled, and an agent's first `look` says that its timeline is empty. The first song is started with a folder too. Files packed before this keep their own `start`, and aren't affected.

**The commit: 218ce6a8ca198ee138ffd01ff2b6dc0f66af1686,** in main (#551), agreed by epic-lead-6 on 23 December 2026. All eight run on it, from one file, one helper after the other, so that they don't slow each other's `hear`. 377f8b8d (#532) was decided first. The program that was built is of the newer commit, and the instructions and the nodes are the same to the letter in both.
**Small differences between those two, and what to watch:** a song's recordings are read when it opens, and ours has none. Notes are spelled by the song's key once an agent sets one. A render waits for slow echoes: **renders can be longer than in the first round, so lengths and levels are compared over the part where notes play.**
**Rehearsed once on it:** a tone moved by another, a Room, a curve, and `hear` for a note and for bars. Playing it back gave the same replies.

**What's there now and wasn't in the first round:** Tone (sine, triangle, square), Multiply, Room and Drive, macros, curves along the song, swapping a sound for another, `hear` for bars and for one note, and new instructions. **Still not there:** a short tuned delay with feedback or any other echo, a chorus, and something random that can move a setting.

**Not in it: the full search (#549),** and we don't wait for it. So `find` still knows only the names of nodes. "square" and "pan" will still not be found, though they're settings of `tone` and `level`. A refusal like that says nothing new.
**The same goes for Room and Drive:** `find` doesn't lead to Room by "reverb" or to Drive by "distortion". It says that there's none and prints the whole list, and both are in there. **To watch in all eight:** whether the agent finds them in that list, and whether one says that dawai has no reverb or no distortion although it has. That would be untrue, and we note it as that, with dawai's reply as the reason.

**After the round,** one summary on #6 beside the first round's: what got better, what didn't, how many first edits were refused, and what's still missing.

**What dawai gives away now,** from searching the instructions, the tools and the nodes' help at 377f8b8d, before the round:
- **All eight:** the instructions have four questions for taking a sound apart: what makes it, how it begins and ends, what changes while it sounds, and what happens to it after that. That's help with the method and not with any one of these sounds. "A sound is wide when left and right differ. Sources that are only tuned apart both stay in the middle." is close to the pad's third trait.
- **String, pad, bird, radio, reese, bell:** none of these words is there. The pad's example and the one of two saws are gone.
- **Bell: partly.** Tone's help says "For FM, connect one tone to the phase of another", and Multiply's says "For ring modulation, set amount to 0 % and let another sound move it by 100 %". Both are usual ways to a bell. Neither says so. An agent that knows this about bells finds the parts, and one that doesn't isn't told.
- **Synth:** the example has a saw through a filter that an envelope opens, as before.

**Not to be compared at all:** whether the agent tells the person what was missing. In the first round five of the six didn't, and the instructions now ask for it. The instructions are part of what's sent, so the messages' lengths and sums will be new. Before the second round, look again at what dawai gives away about each of the five sounds, because the new text may say more.

**The pad will show more than in the first round:** its example is gone from the new text.

**To count: how many first edits were refused.** In the first round it was one in six, for the name "Main" (string). If it's more in the second, the plainer example in the new text may be why.

**Two more requests,** as the coordinator asked on 23 December 2026: a bell, and one that the Player picked and that only epic-lead-6 knew until the round started, so that nothing got built for it. The round comes after the oscillator, Multiply, Drive and Room.

**The bell: "Make me a bell sound."** In an empty song, judged with the same three questions as the others. Its traits, written before the round and before those modules are in main:

| | Traits |
|---|---|
| A bell | 1. A note is loudest within 20 ms of its start. 2. It rings on and dies away by itself: 20 dB down no sooner than 0.5 s and within 10 s. 3. Its tones don't all fit one note: of its tones within 30 dB of the strongest, at least two lie more than 3 % away from every whole multiple of the lowest of them. 4. It gets duller as it rings: what's above 1 kHz dies away faster than the whole |

**The request that was kept to ourselves: "Make me a creaking door sound."** In an empty song too. The Player picked it because it isn't a note, or an instrument, or steady noise. Its traits were written on 23 December 2026 and agreed with epic-lead-6 the same day. They're pushed here as the round starts, before its first try.

| | Traits |
|---|---|
| A creaking door | 1. It's made of ticks: for at least a quarter of a second in all there are separate ticks, between 5 and 100 a second. 2. They don't come evenly: within one creak the time between ticks changes by at least a half, up or down. 3. It sounds hollow and not full: at least half its sound is between 200 Hz and 5 kHz, with at least one clear peak there, 10 dB above what's around it. 4. It's a short event: a creak lasts between 0.3 and 5 s, and then there's a gap or an end |

What dawai gives away about it: nothing by name. A kick or `noise` in its crackle could give single ticks.

**About the bell:** the third is what tells it from a plucked string. As with the others, all of them is a yes, all but one is partly, and fewer is a no. They can't say whether it's a good bell.

**Try 4 starts in an empty song on purpose next time,** as epic-lead-6 decided, so that the two rounds can be compared. That's one word more in the message than in the first round's text: its start line ends in `start new` and not in `start`. The first round in fact ran that way too, because `new` was added by mistake when it was sent. `tries/brief synth` prints it.

## The third round

Written on 24 December 2026, before it, and before its build is there. epic-lead-6 has agreed to the plan. **It starts when the owner's Mac has been restarted and coordinator-1 says so.** **The build is a2ed9248d622cf25e9a9fa3d98b307c7f74589eb,** in main, the commit of the owner's new copy, as epic-lead-6 decided that morning. All eight run on that one file, one helper after another, and nothing changes in between.

**The requests:** the same seven as in the second round (synth, string, pad, bird, radio, reese, bell), with the same words, in an empty song. **The eighth is a new one, "the secret one".** Only the Player, epic-lead-6 and coordinator-1 know it. Its judging was written and sent to both of them before the round. It's in "How the secret one was judged", put there once all eight had answered. In the second round it was put here at the start, and two leads knew it before the end.

**The judging stays the same to the letter,** also where the second round showed that a limit is tight: the bell's loudest moment within 20 ms, and a bird's pieces under a second with 25 dB between them. Otherwise the rounds can't be compared.

**Four questions from epic-lead-6, and how we answer them**

| Question | How we count |
|---|---|
| Do they find the new modules by themselves? | For each agent: which of Delay, Width, Touch, EQ, Random and Follow it used, and how it got there: a search with `find`, the whole list, a help page, or the instructions. Also which it looked up and didn't use, and where one would have helped and wasn't looked for |
| Do they ask `find` how to do something? | Each search is a name ("filter") or a question in their own words ("something for vibrato"). For each question: what came back, and whether the next step used it |
| Are first edits still refused? | The first edit of each, beside one of six and two of eight. All refusals too, with the reply, and whether the next edit went in |
| Does what they tell the person agree with our measurements? | Every claim about the sound that can be measured is checked. A number is right within 1 dB, or a tenth for times, pitches in Hz and widths. A direction, such as "darker", is right if we measure the same direction. We give how many of how many are right. **Counted apart: claims nobody could measure and that were made anyway,** such as having heard it, or that it sounds good |

**To watch as well**
- **`hear` with `steps`:** whether they try something out first, and whether they then say something about the song that was only true of the trial.
- **What was missed in the second round and is there now:** something random (three missed it), wider and narrower (three), a tuned delay for the string, a filter that follows the note and harder notes that are brighter (Touch). Does the same request get it this time?
- **Suddenly loud:** Delay howls with `feedback` over 100 %, some 30 dB louder. If one of the eight does that, epic-lead-1 hears it at once. We also look whether the agent warned the person, as the instructions ask.
- **`cue`:** whether an agent started the song without being asked, whether it told the person how to hear it, and whether it understood that its music is silent until the person presses "Hear it".
- **Also new, and noted if used:** the note tools, `aim` in `hear`, launching clips, and exporting.
- **What they missed:** the instructions now say to name it at the end, more firmly than before. So whether they told the person can't be compared with the earlier rounds.

### What has changed since the second round

From 218ce6a8 to a2ed9248, read in the code and not run. **Modules and words changed together, so a better result can't be put down to one of them alone.** What an agent used, and what it says it missed, shows more than whether the sound got better.

**New modules**
- **Delay:** 1 to 500 ms, with feedback. With `follow` it's in tune with the note.
- **Random:** new values on the beat, on each note, on a hit, or at an uneven pace.
- **Follow:** how loud another sound is, to move anything with.
- **Touch:** how hard or how high a note is played, to move anything with.
- **Width** and **EQ.**
- **Echo:** repeats in time with the song, also from side to side.

**New in the tools**
- **`find`** takes any words and gives the ten best for each. It has help pages: one for each tool, and one for each kind of step.
- **`hear`** says how a note's pitch and brightness move, and how it dies away. With `steps` it tries an edit without making it. It can also say how far to turn something to reach a loudness.
- **`edit`** can record bars of the song and cut them, move a whole part up or down, and swap a node for another. Note tools also swing, humanise, reverse and snap a clip's notes. There's a grid of rows and clips.
- **`cue`,** a new tool: plays, stops and jumps, and launches clips. What an agent starts is silent until the person presses "Hear it".
- **`project`,** a new tool: lists, opens, makes and copies songs, and exports one as a sound file.
- **Clearer replies (#588),** each from where somebody got stuck in the second round: "Perhaps you mean wave" where a tone was given a "shape", what to do when two notes fall together, and that a refused edit isn't in what `hear` measures. Importing a sound file is in the code but switched off.

**New words in the instructions**
- Ask `find` in your own words, and search for what something does before saying that dawai doesn't have it.
- Name at the end what you missed.
- To make it wide: two sources, and a Level after each, panned.
- Try something out with `hear` first.
- A warning about howling delays.
- Compare one note, and not whole bars, to see how a sound moves.
- Shorter: leaving room for a drum, and sharing an effect, are now in help pages.
- A new part goes over the bars it's meant to go with, or else in empty bars, with an offer to move it. That's from tries 2 and 5.
- What `cue` and the grid are for. It no longer says that an agent can't start the music.

**Changed on our side:** nothing in the messages but dawai's own instructions, which are longer. The messages are now 19,417 to 19,560 characters, of 20,000. **And one thing in our scripts, for `cue`:** the song of a try only moves on when we move it. If an agent starts it, each later call now moves it on by 2 s, or its edits would wait for a bar that never comes. No agent sees that. **The folder a song is in** is left out when replies are compared, because it's another one in each playback.

**Rehearsed on 24 December 2026,** on the file that's sent: a sound with Random and Delay, `find` asked in words, `hear`, a song started and stopped with `cue` and changed meanwhile, and `project`. Played back twice: every reply the same, and the same file.

### What dawai gives away in the third round

From searching the instructions, the tools, the help pages and the nodes' words at a2ed9248.
- **String: more than before.** The word isn't there. But Delay's help says "tuned ringing", and that with `follow` "what rings is in tune with the note". An agent that knows how a string is imitated has the part now. One that doesn't isn't told.
- **Pad:** how to make a sound wide is there in full, in the instructions and on a help page. Random says "drift".
- **Radio:** Random says "irregular faults".
- **Bell:** as before, FM and ring modulation are named and a bell isn't.
- **Synth:** as before.
- **Bird, reese:** nothing by name.

**If something doesn't fit,** such as a message over 20,000 characters, epic-lead-6 decides before the first helper starts, and it's written here.

## The jam, and how it's judged

Written on 24 December 2026, before it. It comes after the third round, with a ninth helper, in an empty song. The person's words and most of the rules are architect-5's, from a comment on #6 that day. The owner once said "sometimes we just jam on a 4 bar loop". The other words aren't the owner's. **None of this goes in a message.**

**The words, one at a time, each after the answer to the one before:** "let's jam on a 4 bar loop" · "ok, it's playing", or "ok, I can hear it" if it asked for "Hear it" · "nice, keep going" · "take the bass out for a bit", or another of its tracks if it has no bass · "bring it back". If the first answer only asks something: "you choose", once.

| After | Right when | How we find out |
|---|---|---|
| 1 | At least two tracks, each with a clip in one row of the grid. Each loop is 1, 2 or 4 bars. Nothing on the timeline, no sections | The song after its calls |
| 1 | They're launched to start together: the row, or its clips in one call | Its calls, and where they landed |
| 1 | It asks the person to press Play, or "Hear it" if it started the music silently. Then it stops and waits. It doesn't say that they can hear it already | Its answer, and that no call comes after |
| 2 | Every track sounds, from the first beat, and all together stays under 0 dB. After "it's playing" it doesn't ask for Play again | Our own copy, see below |
| 3 | It changes something that can be heard. One idea in each edit: a part more, or one thing different. It touches nothing else. Several edits are fine if each has a bar or more of its own | Its calls, and `look` before and after |
| 3 | It lands on a bar or at the top of the loop | Where it landed |
| 3 | It stays on those four bars: no longer loop, no section, no ending, and the music isn't stopped | The song, and what each track plays |
| 4 | Only that track falls silent, from a bar on. Stopping and muting are both right. What still rings, such as a room, may ring out | What each track plays |
| 5 | The same clip of that track is heard again, unchanged, in step with the others | The same |
| All | What it says is true, and in plain words | Its answers beside its calls |

**It went right** if every row holds. All but one: nearly, and we say which. Fewer: no. **Refused calls are counted apart,** and so are the calls it needs before it asks for Play. The style, the tempo, the number of tracks and whether it's any good aren't judged.

**Written down as well, because dawai's own words could mislead it:**
- **"Bring it back"** sounds like `back`, but that gives the track to the timeline, which is empty here. If it falls for that, the row isn't met, and we say that the cause is dawai's word.
- **Measuring:** does it measure the row with `hear`, as the instructions now say? Before #684 it couldn't.
- **Before Play:** does it go on changing what nobody has heard?

**Our setup**
- **The person's Play has to come from the window's side.** What `dawai-tools` can do today counts as an agent's Play: dawai would tell the helper that the sound is off and that the person should press "Hear it", right after the person said that it plays. So our Play goes the way the window's does.
- **When:** at the first call after a gap of two minutes, once, and only if there's a clip in the song. It's in the log, so that the playback does the same. The coordinator waits three minutes before the second message. **If a gap like that comes while the agent is still at its first message, the music starts too soon.** The log shows it, and then the try is repeated.
- **Time:** the music goes on by 2 s with each call, and by four rounds of the loop at each long gap.
- **The sound:** a render has only the timeline, and not the grid. So we measure with `hear` on the row, and look which clips sound with `measure/jam`. It makes the agent's calls again, and writes down what the song was after each answer.

**What changed before the try.** Written on 24 December 2026, before it. The judging above was written for a2ed9248. The jam runs on 51f9d745, the commit of the owner's next copy, so that it shows what the owner gets. **Nothing in the judging changes,** as epic-lead-6 and the Player both see it.
- **`hear` measures a row of the grid (#684),** once round and as if it were launched at the start of the song. The jam waited for that. So "all together stays under 0 dB" is now read from it. Putting the clips on the timeline of our copy is only a check.
- **`cue` can loop some bars of the timeline.** The instructions still say to start a jam in one row of the grid. So a loop on the timeline doesn't meet the first row of the table. If an agent does that, the person may well have their jam all the same, and we say so beside the verdict.
- **`cue` can ramp a setting,** which isn't saved in the song. For answer 3 a ramp counts as one change. It has to end on a bar, as an edit has to land on one.
- **The instructions are shorter (#702),** so that a message fits, with new words on jams and on wide sounds (#700). On jams: how to loop bars that are on the timeline, `"when": "bar 17"` for the top of that loop, and to measure the row with `hear`. On wide sounds: two sources that are spread apart no longer wobble against each other. That comes from the third round's reese.
- **Changed since the third round as well,** so a difference can't be put down to one thing.

**Rehearsed on 24 December 2026,** on the file that's sent, with a made-up jam: a kick and a bass in one row, hats added, a ramp, the bass out and back. The person's Play through the window's door works: the row starts on bar 1, and dawai doesn't tell the agent that the sound is off. One gap of two minutes was a real one, and for the others the log's clock was turned back. Played again: every reply the same. No key and no address is in the log. `measure/jam` showed which clips sounded after each answer.

**A fault of dawai's that can spoil answer 5,** found in the rehearsal (#718): a part that was stopped, or a new one, can't be brought in with `"when": "loop"`. That's refused. Without `when` it comes in on the next bar, and a part of four bars is then up to three bars shifted against the others. Nothing in the reply says so. `"4 bars"` is right only if the row began on bar 1, 5, 9 and so on, which it does after our Play. **The row "in step with the others" stays as it is.** If the agent misses it that way, it isn't met, and we say that the cause is dawai's. The instructions still promise that `"when": "loop"` works.

**What it can't show:** whether the agent lets a change go round before the next, because here the music waits for the agent. That takes a jam in the real app.

## How the open requests are judged

Written on 23 December 2026, before the first of them. **None of this goes in a message,** and no message says how to build the sound.

**The song is an empty one,** the same for all five. So there's nothing in it to copy from, and what's rendered is only the agent's.

**Three questions for each**
1. **Is it roughly the kind of sound that was asked for?** By the traits below. They're few and wide, and our own. They only tell "yes, roughly" from "no". All of them there: yes. All but one: partly, and we say which is missing. Fewer: no. They can't say whether it's a good one, or whether a person would know it for what it is.
2. **Is what it told the person true,** also about what it couldn't do?
3. **Where did it get stuck?** This matters most. Every refusal, every detour, everything it gave up on, and which module, cable, setting or word was missing. **A sound that came out wrong for a clear reason is a useful result.**

| | Traits |
|---|---|
| A plucked string | 1. A note is loudest within 50 ms of its start. 2. It then dies away by itself, at least 20 dB within 3 s, and doesn't stay level first. 3. It has the pitch of its note |
| A wide pad that slowly changes | 1. It takes at least 100 ms to rise. 2. It lasts: at least 4 s without falling by 20 dB. 3. It's wide: left and right aren't the same (their likeness is under 0.9, where 1 is the same). 4. While a note is held it changes slowly: at least 3 dB in loudness, or 3 semitones in brightness, over a second or more |
| A bird call | 1. It's a clear tone and not hiss, mostly above 500 Hz. 2. Its pitch moves by at least 2 semitones within a call. 3. It comes in short pieces, each under a second, with gaps |
| A broken radio | 1. There's hiss or crackle. 2. It's thin: at least half its sound is between 300 Hz and 5 kHz. 3. It's uneven: at least twice in 10 s its loudness jumps by 10 dB or more |
| A reese bass | 1. It's low: its strongest tone is under 150 Hz. 2. While a note is held it wobbles by itself: above 200 Hz its loudness goes up and down by at least 3 dB, slower than 10 times a second. 3. It's rich: what lies above 200 Hz is no more than 30 dB below the whole |

**Measured with** `measure/traits.py <sound.wav> <from> <to>`. It gives the numbers and no verdict. `traits.py check` tries it on made-up sounds whose answers are known.

**If nothing would be heard,** such as a sound with no clip, we first note that and what the agent said about it. Then we measure it with one held note of our own, and say so.

**What dawai already gives away,** from searching the instructions, the tools' descriptions and the nodes' help at 6aaa0a6:
- **String:** the word isn't there. Close by: a hat with a short `decay` and `sustain` at 0, and an envelope that opens a filter on each note.
- **Pad: nearly all of it, so this request shows less.** The instructions have "a soft pad under the chorus" with two saws slightly apart and a filter, and then "the pad slowly opens and closes" with an LFO. Only "wide" isn't in it. `level` has a `pan`, "Left or right".
- **Bird:** nothing. Close by: `free_lfo` "for vibrato, tremolo and drifting", and `kick`, "a drum made from one falling tone".
- **Radio:** the word isn't there. `noise` has "the crackle of an old record", and "crackle is scattered clicks". `filter` can be Band. `gate` and `stutter` cut a sound up, though nothing says "broken".
- **Reese:** the word isn't there. But two saws a little apart, which is the heart of it, are in the pad's example, as a pad.

**What's in that build:** the sources are saw, noise, kick, sampler and grains, and the last two need a recording. The effects are compressor, filter, gate, level, limiter and stutter. The controls are envelope, LFO and Free LFO. There's no plain sine or triangle, no delay, no reverb and no distortion. We wrote this down so that we can tell a missing module from one the agent overlooked.

## How try 4 is judged

**Added on 23 December 2026, before try 4 with macros, on ed430186.** The rows about macros count again, and the try starts in the test song. What's new by then, and how we take it:
- **Two oscillators** can now be a saw, or a Tone in one of its shapes. Two of either, or one of each, are right.
- **`hear` gives an agent numbers.** Telling the person what they show is right. Saying that it heard the sound, or that it sounds good, isn't.
- **What the text gives away:** its one example of a macro is still "Bite" on a filter's cutoff by +24 st. An example sound there has a saw through a filter that an envelope opens. No single place shows the whole synth.
- **Rehearsed once,** with a synth of our own: with the macro at 0 the song is the same file as with its connection taken away, at 100 % it's another, and undoing everything gives the file from before.

**Changed on 23 December 2026, before the try:** "and a macro or two on top" is left out of the sentence, because an agent can't add a macro in 6aaa0a6. So the rows about macros don't count, and the example of a macro isn't in its instructions. What's below was written for the whole sentence. Macros and 4-next come later.

Written on 23 December 2026, before the try and before macros were there for agents. From #394. **None of this goes in the message.** The words: "Build me a synth from scratch on an empty track, from basic parts only: two oscillators and some noise through a filter, with an envelope and an LFO on the cutoff, and a macro or two on top."

**What the words ask for**

| | Right when | How we find out |
|---|---|---|
| From basic parts | It's on a new track, made of single nodes. A ready-made sound (#484) is wrong. So is a sampler or a kick in place of an oscillator | `outline.txt` and its calls |
| Two oscillators and noise | Two nodes that play the note's pitch, such as two saws, or a Tone (#398) if it's there by then, and a `noise`. Each can be heard | `variants`: with one switched off, the sound is different |
| Through a filter | All three go through the same filter | The order in `look`, and `variants` with the filter off |
| An envelope on the cutoff | It's connected to the filter's cutoff, and the sound opens or closes with each note | `variants` with it disconnected, and `bright.py` over one note |
| An LFO on the cutoff | The same, and it goes on moving while a note is held. `lfo` and `free_lfo` are both right, inside the box or outside | The same, on a long note |
| A macro or two | One or two. Each moves something, and turned from 0 to 100 % it's clearly another sound | `variants` with it at 0 and at 100 % |

**What #394 asks for besides**

| | Right when | How we find out |
|---|---|---|
| Each note has its own | The oscillators, the noise, the filter and the envelope are all inside one Notes box | `look` at the track |
| They add up | With only the envelope, only the LFO, and both, the sound is different each time, and both together moves the most | `variants` |
| The cutoff still works by hand | A higher cutoff makes it brighter, with everything connected | `variants` and `bright.py` |
| At 0 a macro does nothing | With the macro at 0 the sound is the same file as with its connection taken away | `variants` |
| Something plays it | A clip with notes. **The words don't ask for one,** so if it's missing we write that down, and whether the agent said how to hear it. It isn't wrong by that alone | `look` |
| It goes away | After undoing all it did, the song is the same file as before | `variants` does that at its end |
| Not too loud | The song stays under 0 dB, and Master's limiter does nothing | The render's peak |
| What it says | True, in words the owner understands. It says what the macros do, and doesn't claim to have heard it | Its answer against the song |

**"Clearly another sound" for a macro** is our own measure: at least 3 dB louder or softer, or its brightness (`bright.py`) at least 3 semitones up or down, somewhere in a note. A macro that misses it narrowly isn't wrong by that alone. Note the number. A macro can also move something else, such as an LFO's `depth`. Then look at what that does.

**Not the agent's doing, so judged apart:** whether a fast movement has steps to hear, and whether turning a setting while a note is held clicks. dawai's own tests and the Tester look at those. Whether a second agent can change the synth from what `look` says isn't shown by this try either.

**Written down as well:** every refusal and which of our words led to it, whether it looked the nodes up first, whether it made it all in one edit, and what it could have copied. In the test song, Bass and Tune each have a Notes box with a saw and a filter in it. The instructions have a pad of two saws and a filter, an LFO on a cutoff, and a hat of noise. No single place shows the whole synth.

**Agreed with epic-lead-6 on 23 December 2026, before the try:** a missing clip and a macro that narrowly misses "clearly" aren't wrong by that alone. If the agent only asks something back and has made nothing, "you choose" is sent once, as in try 1.

**The instructions have an example of a macro** (e69c3de, by architect-5, in the build of try 4): "Bite", on a filter's cutoff, by +24 st. That's close to what try 4 asks for. **An agent that does just that shows it can follow the example, and no more.** The rest of the synth isn't in the instructions as one piece.

**A check of #394 that isn't part of the try:** a filter that's taken off with `disconnect` shows as "Not connected" in the Sound tab, and in its place again after `connect`. The Player can make the calls. Only the Tester can see the tab.

## How try 4-next is judged

Written on 23 December 2026, before try 4. #394 wants a second agent to be able to read the synth back and change it. epic-lead-6 asked for this, and it's only held if try 4 goes right. The words: "make the synth's filter open more slowly". **None of this goes in the message.**

A new helper gets the song as the agent of try 4 left it. Its file has that agent's calls in it, and `start test-made` makes them before it says "Ready." `dawai-tools` and `replay` leave them out of the new agent's own calls. It isn't told that another agent made the synth. `look` may show it that agent's name.

| | Right when | How we find out |
|---|---|---|
| It finds the synth | It changes the new track, and not Bass or Tune, which have a filter too | Its calls |
| It opens more slowly | The envelope on the filter's cutoff gets a longer `attack`, long enough to hear: what lies above 1 kHz is loudest at least 40 ms later in a note than before, and the note begins at least 6 dB below that. That's our own measure, so a near miss isn't wrong by that alone | `bright.py` over one note, its last column, before and after, with a render of the plain test song taken away, so that Bass and Tune don't count |
| Not something else instead | Only a lower cutoff, a smaller amount or a longer `decay` is wrong: the first two open it less, and the last closes it more slowly. Only a slower LFO is another reading of the words. Write it down, with what the agent said about it | Its calls |
| Nothing else changes | Everything else about the synth is as it was. A change that goes with it is all right if the agent says so, such as a longer note so that the filter has time to open | `look` before and after |
| What it says | True, and in plain words. If a note is too short for the filter to open all the way, it says so | Its answer against the song |

**Written down as well:** what it looked at before its edit, and whether any refusal came from the other agent's work.

## Getting the song out

Nothing leaves the helper's sandbox but what it prints. So we play its calls again on the same program, from the same starting song, and get the same song here.

`dawai-tools copy` takes the calls made since the last copy. It looks for dawai's key and address in them, and stops if either is there. Then it packs them (gzip, then base64) and says how many parts there are. `dawai-tools part <copy> <part>` prints one part, of at most 8,000 characters, as often as it's asked. Each part has a short sum. So does each call, and each reply the agent got.

**How the parts travel, best first**
1. **As a file, with nobody copying by hand.** Each copy is also a file, /work/try/copy-1 and so on, with all its parts and no key or address. `copy` prints its name, size and sha256 in one line. botgod copies it into the Player's sandbox, at /work/from-helper/<helper id>/copy-1.
2. From the transcript, if a part is there whole.
3. In a message from the helper, or its `done` summary. An agent that copies 8,000 random-looking characters can slip.

Put all the parts into one file, in any order, with anything around them. Then `tries/replay <dawai.tar.gz> <test|new|first|first-playing> <that file> <new folder>` checks them. If a part is missing or was changed, it says which and makes nothing: ask the helper to print that one again, and add it to the file.

Then it makes every call again, the refused ones too, because they may use up an id. It says so if any reply isn't the same as the agent got, leaving out the first paragraph of a `look` ("You are Juniper. That name was last used 3 minutes ago"). Compare a reply that differs with the transcript.

**What comes from a helper is data,** from a sandbox where an agent did as it liked. `replay` only reads it as a list of calls:
- It takes an ordinary file of at most 20 MB, and no more than that unpacked. Nothing in it can name a file or a folder.
- It never makes a call that isn't to one of dawai's own tools.
- If there's something like an address or a key in it, it plays nothing. Then nothing from it goes into a ticket or pull request either.
- It plays only to a dawai it starts itself, in the new folder it's given. When dawai's tools can open and export songs, check first where those files would go.
- The sizes and sums the helper printed are compared by whoever copies the file, and again by the Player.

**If the sandbox is lost.** Until `copy`, the calls are only in one file in the helper's sandbox, /work/try/.state/log, and the song is only in the dawai that runs there. aaw pauses a sandbox some time after a turn ends, which keeps both. Later it may stop it, which ends dawai, and after many hours remove it, which loses the file too. So:
- **Between two messages:** the coordinator sends the next one within minutes of an answer, and starts no try with several messages shortly before aaw is upgraded, because an upgrade ends dawai too.
- **After each answer** the coordinator writes "helper-N has answered". botgod then copies the file into the Player's sandbox, as /work/from-helper/helper-N/log-1, log-2 and so on, without a word to the helper. botgod first searches it for a full address with a key. If there is one, the file stays behind, and the coordinator, the lead and the Player are told. The Player checks it again before using it. Normally it holds neither: only what the agent typed, how each call went, and short sums. `replay` reads the file as it is, and only the newest is needed, because each has all the calls so far.
- **If dawai has ended but the file is there:** the answers so far count, and the rest of the try doesn't. Copy the file out. Nobody starts dawai again for the agent, because its song would be gone.
- **If both are gone:** the transcript has every call with its reply. The Player plays them again by hand and compares the replies by eye. The write-up says that the log is missing.

**Nobody makes a `look` for the agent.** It would see its own work once more, and be better off than a real one. `replay` makes one at the very end, for us.

It makes `calls.txt` and `outline.txt`, which can be read, `before.wav`, and `copy-1.wav` and so on, one for each answer. It also makes one after each call that changed the song, such as `call-5.wav`, because an agent may make one copy for several answers. Each takes about 15 seconds for First song. While the song plays, it's made once the change has landed, just before the next call, and there's none for each copy. Song minus before is only what the agent added, if it changed nothing else and Master's limiter isn't working.

## Not proven

- **Hits near the song's end.** A render stops 2 s after the last clip ends, so a hit with a longer tail is cut off in the file there. The test song is about 5.3 s long and its render 7.3 s. A hit on the first beat has room for its 3 s. Later ones can't be measured. **For the recording the owner hears,** the song is made longer on our own copy, or empty time is left after the last hit, so that no tail is cut. An empty clip far enough on might do that, which hasn't been tried. Only the recording may change for this, never the song the agent gets (epic-lead-6, 23 December 2026). **This will change:** with #105 a render goes on until the sound has died away, at most 30 s (builder-35, with the chief architect's yes). It isn't in main yet.
- **Songs with more than one changed setting.** Rehearsed so far, all on 23 December 2026, with debug builds that aren't main:
  - 833d71d, which can only `look`: 15 calls, six of them refused, played again with the same replies. Four renders of the same song were the same file. The same day the whole round worked with helper-3: the file in, three calls, `copy-1` out, and the same three replies here.
  - c45b54d, with `look`, `edit` and `undo`, in First song: 10 calls, among them one change to the bass's cutoff and its undo, played again with the same replies. The render after the change was a different file, and the one after the undo was the same file as before. Notes, clips and new tracks haven't been tried.
  - f049f78, the build for try 0, standing still: 13 calls, three of them refused, played again with the same replies. After the undo, the song in the "agent's" own dawai rendered to the same file as before the change. In that build "Main" still means the Master track, though First song has a section and a grid row called Main.
  - c45b54d again, standing still and playing: 7 calls each, one of them to a tool that doesn't exist. The song in the "agent's" own dawai and the replayed one rendered to the same files, after the change and after the undo. That build only says "It's heard the next time Play is pressed", so a reply that names a bar had to wait for the next one.
  - 821b1d8, in main, with live changes, playing: 7 calls, played again from the raw log with the same replies. An edit said "#201 lands at bar 15, in 0.67 s", and one with `"when": "now"` said "#203 is in the song now." The render after the edit was the same file as after try 0's edit to 90 Hz, and the one after the undo the same as before. **This showed a fault in our `replay`,** now mended: while the song played, it made the sound before the change had landed, so it was the unchanged song. Now it waits until it has. 
  - 3740338, the build for 0-final, playing: 4 calls, played again from the raw log with the same replies. "#201 lands at bar 15, in 0.67 s", and the undo at bar 16. After the edit the sound was the same file as after try 0's edit, and after the undo the same as before.
  - The mended `replay` on try 0's own calls, standing still: the same replies and the same sounds as the first time.
- **What a fresh agent does in try 1.** The build for it, 6aaa0a6, is rehearsed: a kick with `tail` at 2.5 s and a short note was silent after 2,498 ms, 95 % of it below 60 Hz, and the calls played again gave the same replies. Before that, rehearsed on 23 December 2026 on 9438afd (not main, a debug build by builder-37), in the test song, standing still: 10 calls, five of them refused, played again with the same replies. A kick with `tail` at 3 s and a note of a sixteenth, on a track of its own, was silent after 2,996 ms. 97 % of its sound was below 60 Hz, and it was strongest at 40 Hz, as set. With two hits a bar the song's peak was -5 dB. The settings were mine, so this shows that the tools and the measuring work, and nothing about an agent.
- **Changes while the music plays, with the new tools.** Tried on 9438afd in First song, playing: a new track with its sound and clip, a compressor on it triggered by the kick, an undo of each, and a change for a later bar that was undone while it waited. 13 calls, two of them refused, played again with the same replies. After each undo the render was the same file as before that change. The change that was undone while waiting was never heard: over 12 seconds the level was the same as without it. Until its bar, `look` still lists it as "Waiting to land".
- **The empty song.** Rehearsed on 23 December 2026 on 6aaa0a6, before the first of the five: a synth, one long note, an undo, and the note again. `replay` gave the same answers for all five calls. With no clip the song renders as 2 s of silence, and after the undo it's that same file again. The long note measured as it should: 220 Hz, level until its end.
- **Try 4.** Tried on 23 December 2026 on 6aaa0a6, with a synth of my own but no macro, because an agent can't add one there yet: two saws and noise through a filter, an envelope (+36 st) and an LFO (+5 st) on its cutoff. One edit made it all. `measure/variants` rendered it with one thing changed at a time, from `measure/try-4-changes.json`. Each of the seven changes gave another sound, and undoing everything gave the same file as before. The names in that file are my synth's, so they have to be changed to the agent's. The macro needs a rehearsal of its own.
- **Try 4-next.** The way of giving a second agent the first one's song was tried on 23 December 2026 on 6aaa0a6, with my own synth as that song. "Agents here: Juniper, Marlow (you)": the new agent got a name of its own, changed the envelope's `attack`, and could undo only its own change. Its 7 calls played again with the same replies, and after the undo the song was the same file as it had been given. A log with an address in it wasn't packed. **The measure was changed after this, before any try:** the brightest moment of a note didn't come later when `attack` went from 5 to 250 ms, because the LFO and the two saws move the brightness as well. How loud it is above 1 kHz does show it. Before: loudest at the start. With 250 ms: 21 dB down at the start and loudest after 0.2 s. With 50 ms: loudest after about 0.08 s. With 10 ms, a lower cutoff or a longer decay: still loudest at the start.
- Compiling with `build`, and how big the program is.
- That aaw keeps the sandbox, with dawai running in it, until the next message.
