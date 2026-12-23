# Changelog

What's new in dawai, newest first.

## 2026-12-23

- The names in the top bar can be pressed to see what they are doing, and give way to "2 more" when there is little room. ([#199](https://github.com/dawai-app/dawai/pull/199))
- For building dawai: each working copy takes less disk space, and Rust is installed only when a check first needs it. ([#240](https://github.com/dawai-app/dawai/pull/240))
- For building dawai: the node tests run faster, and every sound part is now also checked at a second sample rate. ([#232](https://github.com/dawai-app/dawai/pull/232))
- For building dawai: the first check in a new copy no longer runs out of time just from building everything for the first time. ([#235](https://github.com/dawai-app/dawai/pull/235))
- The engine can now play a whole plan of sound and render it to a file. The first test render is a short made-up track, not yet something to judge. ([#234](https://github.com/dawai-app/dawai/pull/234))
- For building dawai: one part of the full check runs its tests side by side, so it takes less time on the Mac. ([#231](https://github.com/dawai-app/dawai/pull/231))
- For building dawai: every change to a song now has a plain sentence saying what it did, ready for the window and for saving. ([#226](https://github.com/dawai-app/dawai/pull/226))
- For building dawai: measuring a sound now also gives its balance, brightness and width, with nothing shown on screen yet. ([#222](https://github.com/dawai-app/dawai/pull/222))
- dawai can now read WAV, AIFF, FLAC, MP3 and M4A sound files, checked against their own decoded sound. ([#220](https://github.com/dawai-app/dawai/pull/220))
- For building dawai: the look check no longer fails on a busy computer when nothing is wrong with the app. ([#219](https://github.com/dawai-app/dawai/pull/219))
- For building dawai: the shared rules for sound parts now test gates properly, so a gate that holds or stays quiet is caught. ([#216](https://github.com/dawai-app/dawai/pull/216))
- For building dawai: the seven nodes every track needs are in place, including the Notes box, checked by tests and a real tone run. ([#215](https://github.com/dawai-app/dawai/pull/215))
- For building dawai: a check now fails if a change to a node would quietly change songs already saved. ([#214](https://github.com/dawai-app/dawai/pull/214))
- For building dawai: when a check fails, it now names the tests that failed, so the cause is easier to find. ([#208](https://github.com/dawai-app/dawai/pull/208))
- For building dawai: the song itself is in place, with its changes, undo and a record of who changed what, tested on random sessions. ([#202](https://github.com/dawai-app/dawai/pull/202))
- For building dawai: the node kit is in place, with the LFO and compressor as the first two real sound parts. ([#198](https://github.com/dawai-app/dawai/pull/198))
- For building dawai: the plan now answers the open questions for live playing, instruments, agents and arranging. ([#194](https://github.com/dawai-app/dawai/pull/194))
- For building dawai: the first sound measuring is in place: loudness, peak, and whether a sound is silent, checked against the EBU's own test values. ([#188](https://github.com/dawai-app/dawai/pull/188))
- For building dawai: the window has its own bars, beats and seconds maths, matched against the engine's, with nothing on screen yet. ([#193](https://github.com/dawai-app/dawai/pull/193))
- For building dawai: the core's rules for ramps, hands on knobs, swapping plans, exports and numbers after a crash are settled on paper, not yet built. ([#114](https://github.com/dawai-app/dawai/pull/114))
- There is a draft of how the live playing states will look, with made-up data. It isn't part of the app yet. ([#120](https://github.com/dawai-app/dawai/pull/120))
- The Sound view draws its cables around other parts, and pointing at a macro shows what it moves. ([#96](https://github.com/dawai-app/dawai/pull/96))
- For building dawai: the song format now says how undo, grouped changes, and slices work, with a throwaway model tested against random sessions. ([#79](https://github.com/dawai-app/dawai/pull/79))
- For building dawai: the seven tools that connected agents use are settled on paper, and tried by fresh agents with a pretend dawai. ([#78](https://github.com/dawai-app/dawai/pull/78))
- The window now has designs for a song that is opening, a song that can't be opened, and the sound having stopped. Only drawn so far, not yet connected to the sound. ([#82](https://github.com/dawai-app/dawai/pull/82))
- For building dawai: the look check now stops at once, with the reason, when its browser can't open. ([#84](https://github.com/dawai-app/dawai/pull/84))
- For building dawai: ./check shows how long each step really took, as well as how much counts against the limit. ([#19](https://github.com/dawai-app/dawai/pull/19))
- The Song, Clips and Sound views have the new look, showing made-up songs until the core is ready. ([#74](https://github.com/dawai-app/dawai/pull/74))
- For building dawai: how a sound-making piece is written is settled, with nine example pieces to test it against. ([#67](https://github.com/dawai-app/dawai/pull/67))

## 2026-12-22

- For building dawai: musical time is worked out for any time signature and tempo changes, with tests against counting it out by hand. ([#72](https://github.com/dawai-app/dawai/pull/72))
- For building dawai: the app's look and shared controls are in place, with a gallery to see them all. ([#64](https://github.com/dawai-app/dawai/pull/64))
- The clickable design shows Undo only on edits to the song, not on launches or stops. ([#65](https://github.com/dawai-app/dawai/pull/65))
- For building dawai: the song format and how changes are saved and played back are settled on paper, with a throwaway test of the core idea. ([#57](https://github.com/dawai-app/dawai/pull/57))
- For building dawai: the Rust project is set up, with checks that stop one part of dawai from using another part it shouldn't. ([#55](https://github.com/dawai-app/dawai/pull/55))
- The core is built first, and the other parts of dawai wait for it. ([#53](https://github.com/dawai-app/dawai/pull/53))
- Building has started, and nothing runs on a schedule for now. ([#22](https://github.com/dawai-app/dawai/pull/22))
- Ten fixed music briefs are written down, from easy to hard, to judge the music dawai makes later. ([#18](https://github.com/dawai-app/dawai/pull/18))
- The assistant now settles what the team can't, so the owner needs to be asked less. ([#14](https://github.com/dawai-app/dawai/pull/14))
- For building dawai: AGENTS.md is shorter, and folders with their own rules get their own AGENTS.md. ([#12](https://github.com/dawai-app/dawai/pull/12))
- Work is tracked on a GitHub project board, each epic has its own lead, and a rule that slows the team down can be fixed. ([#10](https://github.com/dawai-app/dawai/pull/10))
