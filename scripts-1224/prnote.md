**What changes:** `hear` can play one note by itself, and it names what breaks on the way.

- **One note:** `{"what": ["bass"], "note": "C2 2 v100"}` plays it alone through that track and Master, and measures it as it does bars. It also says when the note is loudest and how long it rings. It's heard until it has been quiet for 2 seconds, at most 10 seconds after it ends.
- **Automation is left out of a note:** every setting is as it's set. At bar 1 automation could hold a filter shut, and an agent wouldn't hear its own edit. If the track has automation, the reply says it's left out.
- **"No recording for E2":** if recordings are all a track plays, and it has none for these notes, the reply says so, and which notes it has some for. This holds for bars too.
- **A node that breaks while `hear` plays is named** (#506), with what to do. The old words for that could never be reached, because the engine switches such a node off first, so they're gone.

- **"Still busy" is only said when it's true** (found by player-1): only if the stretch would fit easily when nothing else is first. Otherwise it's "would take too long", with the bars that fit.
- **A note ends by the song's own tempo** (found by reviewer-100), also when a new tempo is still waiting to be heard.

It's the same render as before, on a copy of the song with only that note in it.

**What I ran, in Docker, with main (631e95b) in it**
- **At 0b44fd12, the newest commit:** every step of `./check quick` passed, 354 tests in `tools` and `dawai`, the crates this reaches. As a whole it says "failed", because it went over its 30 s: 36.9 s by the clock, 20.6 of them building, with two processors beside other builds. At c63e6664, before the last three changes, it passed in 19.4 s.
- **One real use, at c63e6664:** an agent's calls to a running dawai with our first song. Notes on the bass, kick and pad took 0.1 to 0.3 s. The bass note was loudest after 15 ms and rang for 37 ms, the pad for 676 ms. A note of 100,000 beats was refused after 1.5 s.
- **Three planted faults, at c63e6664.** One was noticed. For the other two (other tracks being heard, and a steady tone called loudest at its end) the code was right but no test held it. Each has a test now and is noticed.

**Not checked**
- The full check, and nothing ran on a Mac.
- A real node that breaks, or a real recording: tests stand in for both.
- A note outside the range of a Notes box is silent, and the reply still says "it isn't clear why". I saw that with E5 on the kick. It comes next, in #519 and #524.
- No fresh agent has tried it.

- The last three changes (the two just above and architect-5's lines for agents) have their tests, but no new real use and no planted faults.

**Yes:** architect-5's for the words is given. The chief architect's is for c63e6664; the changes since are with them.

Closes #506
Closes #105

What #105 asked for is in with this, except that nobody has listened to our own sounds beside their numbers: that needs a person, and has a ticket of its own.

Built with [aaw](https://github.com/colinhallett/aaw)
