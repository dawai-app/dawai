**What changes:** agents can hear the song as numbers. The second of two for #105, on top of #494. One note by itself comes in the next, small one.

**What an agent can do now**
- `{"bars": "17-24"}` measures the whole mix and every track by itself: loudness, peak, brightness, width, balance, notes and their range. With `"what": ["bass"]` it hears only those, while the others play on unheard.
- **Silence says why:** no clip, no notes, muted, level off, or no Notes box. If it isn't certain, it says that. Recordings that aren't loaded are named.
- **Edits that wait to land are in it,** and the first line names them. What's playing isn't touched.
- **What would take too long is refused early,** with how many bars would fit. It finds that out by timing this song on this computer for 1.5 seconds. No call takes more than about 48 seconds.

**How:** the song is only needed for a moment, to hand over a copy. The rest happens on the one thread that renders and gives way to the sound, and the call waits on its own thread. `tools` now uses `measure`, so checks/parts.json has that too.

**plan/tools.md** says what's there now and what comes later. The introduction agents read no longer says they can't measure.

**What I ran, in Docker**
- **On 7f05fe8, with saving in it: all 1,303 tests of `./check quick` passed,** and so did its other steps. **But it failed on its time: about 48 of its 30 s.** The change reaches every crate. Tests 37.0 s, lint 9.8 s. Most processor time: song's saving.rs 20.6 s, nodes 14.2 s, mac's instant.rs 8.3 s, dawai's speakers.rs 7.6 s and plays.rs 6.2 s. The Mac wasn't calm. Before saving it took about 40 s. The chief architect says this doesn't hold it up, and that the full check decides. It's on #452.
- **One real use, on 4c33181:** an agent's calls to a running dawai with our first song. Eight bars with seven tracks took 3.2 s, with the slower build for tests. Turning the kick down 11 dB read as 11 dB less. Bars 1-999 were refused after 1.5 s: "hear can do about 158 bars of this song at once".
- **Five planted faults:** three were noticed. Two weren't: the end of cut-out bars not being faded, and "It's muted" being said though the mute is automated. The code was right in both. Each has a test now, and those pass. I didn't plant the two again.

**Not checked**
- **69af8b1, with the guard (#507) in it, isn't compiled yet.** Two clashes were settled, and three calls in tests and an example got its new field.
- The full check.
- Whether a long render beside playing adds dropouts on the Mac. tester-1 tries that.
- How long it takes with 30 tracks. `cargo run --release -p dawai --example edit_speed` prints it now, and nobody has run it.
- No fresh agent has tried it.

**Reading it:** only the commits after #494's are new: https://github.com/dawai-app/dawai/compare/hear-render...hear-tool

**Yes:** architect-5's for the words, and the chief architect's at 7f05fe8 (plan/tools.md, checks/parts.json, and the length being worked out by timing). A node that breaks while it plays isn't named yet: that's #506, in the next pull request.

Part of #105.

Built with [aaw](https://github.com/colinhallett/aaw)
