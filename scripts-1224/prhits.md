**What changes:** an agent can cut a sample at its hits: `{"set": {"break.slices": "hits"}}`. It's the second part of #403. #390 (bars of the song become a recording) stands on its way of doing slow work.

- **Each slice starts 2 ms before its hit,** at the places `measure` gives. What's heard before the first hit gets a slice of its own. Of more than 64, the strongest are used, and the reply says so. No clear hits, a missing file or a recording over ten minutes is refused in words, and nothing changes.
- **Slow work never holds up the song.** `edit` runs until it needs the hits. Then it leaves everything as it was, the hits are looked for on a thread of their own, and `edit` runs again from the start with what was found. Only the last run changes the song. Music and everyone's edits go on meanwhile.
- **Checked again before anything changes:** is the agent still there, is dawai still open, is there time left of the 50 seconds, is the sample still there and the same, has the bar that was asked for gone by?
- **Also in here, #472:** a test that starts dawai again on its old port goes on if another program took that port in between. It tries three times, as another test did already.

**To read only this change,** without the group it stands on (#561): https://github.com/dawai-app/dawai/compare/7966f361...89b968d7

**What I ran, in Docker at 89b968d7**
- Every step of `./check quick` passed, with every crate tested: 1607 tests, 39 left for the longer checks. It says "failed" on time only: the tests took 32.4 s where 30 is the limit, with other builds running beside it.
- **One real use, at e7b76645:** an agent's calls to a running dawai. Its recording was two bars of our own first song. It found 32 slices, one on every sixteenth, in 0.04 s. Three of them played in a new order from a clip, and `hear` heard them. Then `16 equal`, `hits` again, and an undo, which brought the 16 back.
- **Three planted faults.** Two were noticed: a first run that leaves its steps in the song, and an agent that's gone and still changes it. The third wasn't: the slow part done on the song's own thread. The code was right, but no test held it in the real program. It has one now, and the fault is noticed.
- Two of my own tests failed at first, because of their own numbers: hits only 25 ms apart, which count as one, and a drum that begins with the very first sample.
- **#472, tried four ways:** as it is, and with the port taken once, it passes. With the port taken each time, or another port after the restart, it fails, as it should.

**Good to know**
- **A drum that begins with the very first sample of a recording loses a little of its edge,** because every note fades in over 1 ms. In my test its peak was 12 % lower. A cut in the middle doesn't have that, since it starts 2 ms early.
- **No agent is told of `hits` yet.** As #403 says, the line in `edit`'s description goes in with the first way to get a sample into a song, #390 or importing. Until then the sample in my real use was put in by code.
- "Works on a recording made in the same edit" can only be shown with #390, so #403 stays open for that.

**Not checked:** the full check, a Mac, a recording of a real drummer, a long recording in the real program, and music playing while hits are looked for in the real program.

For #403
Closes #472

**Yes needed:** the chief architect's, on the three changes agreed in #403.

Built with [aaw](https://github.com/colinhallett/aaw)
