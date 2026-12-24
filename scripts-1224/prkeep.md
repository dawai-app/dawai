**What changes:** a muted dawai can write what it plays to a file, so a test can look at the sound a person would have heard. The core lead asked for it, so that the Tester can prove a knob is heard while it moves. It has no ticket of its own.

- **How it's asked,** as one line on standard input: `{"do":"keep what plays","seconds":20,"to":"/a/what plays.wav"}`, from 1 to 60 seconds. It answers at once. "How are you" then says how it goes: waiting, going on, done or failed. Only a file that's whole is there.
- **It only works with `--muted`.** Any other dawai refuses in words. The Mac still gets silence.
- **What's in the file** is the sound as the device would have been given it, just before the muting: with the level, the quiet start, pauses and jumps. What nobody pressed Play for in the window is silent in it, as it would be in the room.
- **Where it begins:** with the next sample the song plays. The answer gives that place in the song, and when it was.
- **The audio thread only copies.** The memory is made ready before, and another thread writes the file. If that thread can't keep up, keeping ends and says so, and the song plays on.
- The core lead's request also named `--stepped`. That one has no device whose sound could be kept, so it's refused, and the answer points to `render`.

**What I ran, in Docker at 4ddb2a36, with main (ed430186) in it**
- `./check quick` passed: 13.7 of 30 s, 264 tests in `mac` and `dawai`, the crates this reaches.
- **The main test:** a muted dawai and one that isn't do the same things on a pretend device, through a pause, an edit and a jump. The file is what the second one's device was given, sample for sample.
- **In Docker the real program can only refuse,** because there's no sound device. It did, in the right words.
- **Five planted faults, four noticed.** The fifth takes the newest player as the one the file begins with, and not the one the device named. I first took that for a race, but reviewer-100 found a plain case: two jumps right after each other, with keeping asked for in between. The code picks by number, which is right there. The test for it is in the newest commit.

**On the Mac, by tester-1, at 4ddb2a36, always muted**
- The very first Play after opening, 6 s kept: the file is the song sample for sample, at exactly -24 dB, and the first second rises from -43 to -24 dB.
- No dropouts, no overloads and no memory reserved on the audio thread, before, while keeping and after. The longest wait was 5.2 %.
- Seven more, with changes while it kept: a filter's knob turned by hand (3), its cutoff set by an agent (1) and a kick added by an agent (3). The four filter changes were measured in the file. The kick wasn't measured, but its files are whole. No dropouts, longest wait 8.3 %.

**Since then: tested at 85ec68ee,** the group this goes in with (branch aaw/builder-35-joined-6). It has 675b8588, and stands on #551's group.
- All tests passed, and `./check quick`: 16.3 of 30 s, 995 tests.
- The fifth fault is noticed now, by the new test `asked_between_two_jumps_it_says_where_the_one_it_begins_with_is`.
- By hand: lists of imports in open_song.rs and outside.rs, and one line in keeping.rs, because finishing a sound file now also gives a number (#183). crates/mac is as at 675b8588.
- The real program wasn't tried again after the join.

**Not checked**
- Not tried on a Mac: a Play nobody pressed in the window, a slow or full disk, another rate, and closing the device. The first, the third and the last have tests on a pretend device.
- The full check.

**Yes needed:** the chief architect's (`mac`, plan/core.md) and the Tester's.

Built with [aaw](https://github.com/colinhallett/aaw)

