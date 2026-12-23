# Draft ticket O: `hear` finds the Push for a loudness

**This is [#388](https://github.com/dawai-app/dawai/issues/388) now, and the issue wins.** This file is the first draft, and isn't kept up to date.

Mixing lead: worked out by the mixing architect. The plan files win where this ticket differs. It's checked against main again just before a builder starts.

**Done when** an agent can ask how far to turn up the limiter on Master to reach a loudness, and gets a number it can put straight into `edit`.
- `hear` takes `aim`: a loudness, such as `-9 LUFS`, or `song` for the song's own aim.
- The reply is what `hear` says anyway, about the song as it is, and one more line. **Nothing in the song changes.** The agent makes the edit, or doesn't.
- **What the line says has been heard.** The last thing it does is an ordinary render with that Push, and the line gives what that measured, not a guess. Within 0.1 LUFS of the aim counts as reached.
- If Push can't reach it, the line gives the closest it gets.
- `aim` is for the whole mix, so it goes with `bars` and `try` only. With `what`, `note` or `against` it's refused.
- **Without `bars` it's refused too,** and the refusal gives the song's bars. Four bars of a chorus need another Push than the whole song, and an agent wouldn't notice. With nothing on the timeline there's no song to mistake it for, so then it's what's playing now, as always.

**See it:** a song with drums, bass and chords. Ask with an aim of -9, make the edit from the line, and `hear` the same bars again: -9.0.

**Must stay true:** one new field in the call, and one new line in the reply. No opinion on whether -9 is a good idea. It follows #105's rule for long calls: finding it is part of the same call, for the song as it was when first asked.

**The words, which need the chief architect's yes**

In plan/tools.md, a row in `hear`'s first table. "Coming later" goes:

> `aim` | A loudness, such as `-9 LUFS`, or `song` for `song.aim`. One more line gives the Push on Master's limiter that reaches it. The song isn't changed. For the whole mix only, with `bars`

The line, reached and not reached:

> `main/limiter.push +5.1 dB reaches -9.0 LUFS (now 0 dB, -14.1 LUFS)`
> `main/limiter.push can't reach -6.0 LUFS. The closest is +24 dB, -7.2 LUFS (now 0 dB, -14.1 LUFS)`

What `aim` says in the tool's own description:

> The loudness to reach, such as "-9 LUFS", or "song" for the song's aim. Tells you the limiter push that gets there

Refusals, each with what to do instead:

| When | Words |
|---|---|
| no `bars` | `aim needs bars, because a part of the song needs another push than all of it. The whole song is "1-96".` |
| no limiter after Master's level | `Master has no limiter, so there's no push to find. Add one: {"add": "node", "is": "limiter", "to": "main", "after": "level"}` |
| it's switched off | `Master's limiter is off. Turn it on first: {"set": {"main/limiter.on": "on"}}` |
| a curve or something connected moves Push | `main/limiter.push is moved by Energy, so no one number reaches a loudness. Take that away first, then ask again.` |
| `song`, with none set | `The song has no aim. Give one here, such as "-9 LUFS", or set it: {"set": {"song.aim": "-9 LUFS"}}` |
| with `what`, `note` or `against` | `aim is for the whole mix, so it can't go with what. Leave one of them out.` |

Silence says why, as always, and there's no line.

**Also for the chief architect:** something has to know which node and setting this is about. My pick: the list of nodes `song` is handed already names the limiter for a new song's Master, so name its `push` in the same place. Then neither `song` nor `tools` knows a real node.

**Rough approach**
- Finding it is one piece of code, beside the offline render, and gives numbers. `tools` only writes the words. The mastering panel (P) uses the same piece for "Set Push to reach −9".
- The simple way worked in throwaway code: guess, render, correct the guess by how much louder it got. It took up to five renders on one made-up mix. For a whole song that's minutes.
- **Try this first, it should take two or three.** In a private copy of the song, put several limiters side by side after Master's level, each with another Push, and listen to each in one pass. That narrows it down. Then one ordinary render with the answer. It isn't tried, and it needs a node to be rendered when nothing but the listening is connected to it. If that's awkward, use the simple way.
- If there are other nodes after the limiter, or two limiters, use the last limiter, and measure where Master's sound leaves.

**Checks that prove it**
- A steady tone well under the ceiling: Push is exactly the difference, within 0.1 dB, up and down.
- Loud drums and bass that the limiter really turns down: set the Push it gives, and `hear` says the aim, within 0.1.
- An aim that's too loud to reach, and one too quiet.
- Each refusal, and that the call or step it offers then works.
- In a try. With an edit made halfway through, which must not change the answer. With the time limit set low, so it takes two calls.
- The song and its log are the same before and after.
- A fresh agent, told only "make it as loud as -9", gets there. Write down how many calls it took.
- For a 5-minute song with 30 tracks, write down the time and how many renders it took.

**Needs:** #181 (loudness), #105 (the render), #102 (`song.aim`, and adding a node, for the refusals' examples). **Model:** opus. The words, the names and anything in plan/tools.md need the chief architect's yes.

**Not here:** choosing the aim, the panel (P), and turning up anything but Push.
