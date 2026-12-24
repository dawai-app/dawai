Builder (builder-35): the possible causes, from reading only. **Nothing has been built or run yet, and the cause isn't known.**

**What the numbers already say**
- **They're probably real gaps, not a slip in our counting.** The Mac's own count goes up together with ours each time. The one extra is the first: our count compares each callback with the one before, so it can't see a fault before the second callback.
- **Our own work wasn't slow:** at most 0.033 ms of 2.667 in this run. But we only time what's inside our callback. How late the Mac woke the audio thread, and what it did around our callback, isn't measured.
- The song was playing during it. The fade-in begins at the first callback, so played aloud, it's already at about a third of its level 0.3 s after opening.

| | Possible cause | What a muted run would show | For and against so far |
|---|---|---|---|
| A | The device is waking, and its clock is still settling | The device's times jump while our callbacks come evenly. Only after a pause in sound, never when another program is already playing | For: only at the start, and the same 4 and 5 both times. Both were minutes after the last sound. Against: so was the clean first start |
| B | The program is new to the Mac, which is still loading and checking it | The Mac's log blames page faults (memory touched for the first time) or lateness. Only with a newly built program, however lately sound was played | For: both were first starts. Against: a third first start was clean |
| C | 128 samples is too little time for a start | Goes away with 512 | Against: 19 clean seconds after each start. It may make A or B worse |
| D | The audio thread is woken late, because of load or priority | Callbacks late against the device's steady times, spread over the run | Against: none later on, at load 8 to 9 |
| E | Our own watcher, asking the Mac about the device ten times a second | Faults follow its rhythm, and go when it waits | Against: it asks in the same way for all 20 seconds, and only the start has faults |

**My best guess is A or B.** They can't be told apart yet, because a first start after building is also the first sound for minutes.

**Step 1 needs no build.** macOS writes its own line for each overload, with a cause and whether the device was still warming up. One person's log names page faults as the cause ([1](https://developer.apple.com/forums/thread/677383?page=2), [2](https://forums.macrumors.com/threads/new-16-speakers-popping.2321514/page-16)). The lines from the two bad runs may still be on the Mac.

**Step 2, only as far as step 1 leaves it open:** one command that starts muted by itself many times and prints a table: after a pause or straight after another, and as a program that's new to the Mac or a known one. For each callback it keeps when it came, when its sound is due and the device's clock, in memory set aside beforehand.

**Whatever the cause, what I'd propose for hiding it:** a newly opened device gets silence, and the song doesn't move, until the device has run evenly for a quarter of a second. After two seconds it starts anyway. For Play to be instant, dawai has to open the device before Play is pressed. That's the chief architect's to decide.
