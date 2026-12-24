# What the fresh agents are asked

Each wish goes to one fresh agent first, so four in all, one after the other. Two more for each wish, eight in all, run only if those four leave a doubt. Each gets `page.txt`, the song, one wish and how to try. Nobody helps them. They're Sonnet, the smallest model we'd expect in dawai: if it works for them, it works for the rest.

**The song, as they're told it:** 126 BPM, 4/4, in A minor. Every track plays from bar 1 to bar 32.
- Kick: one bar, four on the floor (36)
- Drums: one bar. Hats (42), open hats (46), claps (39)
- Bass: two bars
- Chord: four bars. Echo: four bars
- Pad: an empty clip of four bars

**The wishes, word for word**

| | |
|---|---|
| `hats` | Every four bars the hats and open hats get a new pattern, and repeat it for those four bars. The claps stay as they are |
| `repeats` | The bass plays its two bars three times as written, and every fourth time an octave higher |
| `plan` | For the first 8 bars only the kick and the drums. At bar 9 the bass comes in, at bar 17 the chord and the echo. For the last 8 of the 32 bars the drums and the bass are out. Do it with a player |
| `melody` | The pad plays a melody you make up, in the song's key, that goes on changing and never plays the same four bars twice. At least a note a bar |

**How they try:** they write a file whose first line is what the player is on (`song`, or a track, for the clip on it), with the code below it. Then they run `four_players try <wish> <file>` and read the reply, as often as they like, at most five times. They're asked not to read anything else, and to stop when they think it's done. At the end they say what was unclear, and what they wished a player were given.

**How it's counted**
- **Works on the first or second go:** the reply isn't a refusal, and `.judged` says yes for that go.
- **Works, but not as wished,** is counted apart, with what was wrong. That's the kind an agent doesn't notice.
- For each that went wrong, one word for why: *remembering* (a variable kept between loops), *random* (new luck in every loop where it should stay), *place* (it needed to know the bar), *shape* (what it gave back), *key*, or *other*.
- **An agent that asks for something a player isn't given** is noted, whatever else it did.

**What would change the plan**
- **A doubt is** any of the four that has no player doing what was wished by its second go, or that asks for something a player isn't given because it couldn't do the wish without. Then the other eight run. (The last part of that was made narrower after the four had run: they're all asked for wishes, so they all had some.)
- Two or more agents stumble over the same thing: the page or what a player is given has to change. The new page is then tried once more on that wish, with a new agent.
- **A job doesn't fit** when two of its three agents have no player that does what was wished by their second go, and the round with the new page doesn't change that. That job then gets a feature of its own.
- If the eight ran, and fewer than ten of the twelve have a working player by their second go: tell the chief architect before #140 starts.

**Four agents show that it can work, not how often.** The write-up says how many there were.
