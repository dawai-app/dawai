# What we measured

22 December 2026, on the owner's Mac: M4 Pro, 14 cores, 48 GB, macOS 27.3. The Mac was in use, with load between 5 and 10, and most figures are single runs. Treat small differences as noise. The test project was tiny, so **these show an approach works, not how fast the real one will be.**

## A voice made of nodes ([code](experiments/voice-cost/))

12 nodes: two saws, mixer, two filters, drive, amp, two envelopes, an LFO and two macros, one driving the other.

| Version | Per voice, per sample | Voices on one core |
|---|---|---|
| Hand-written, one at a time | 7.6 ns | about 2,760 |
| Nodes, one at a time | 16.6 ns | about 1,260 |
| Nodes, 4 together | 4.4 ns | about 4,750 |
| **Nodes, 8 together** | **3.1 ns** | **about 6,800** |
| Nodes, 16 together | 2.5 ns | about 8,500 |

- **64 voices cost 1–8% of one core.** 1% is when full groups of eight share a patch, 8% when only one voice in each group is sounding.
- These voices were mono, with no notes, samples or effects.
- Blocks of 16 to 128 samples changed the result by about 10% or less.

## One file per node, with the rest derived ([code](experiments/one-file-nodes/))

| Test | Result |
|---|---|
| 12,000 random edits, each saved, reopened and compiled, then undone | 0.54 s, all correct |
| Macro → macro → LFO → phaser | Works, with no special code |
| A loop of controls | Refused, naming the nodes, and wrongly one more after the loop |
| Adding a phaser and a stutter | One file each, 35 and 31 lines |
| Three people undoing in any order | 5,959 undone, 1,243 refused with a reason. The project always reopened |
| Edits landing at a musical moment, 27,499 of them | The sound always ended up matching the project. None of 2,671 moves of a setting already sounding had to wait. 1.6% of changes asked for "now" waited whole, 4% in part |

**Mistakes the tests caught or missed**
- JSON numbers didn't read back exactly by default.
- The first landing rule, "wait for anything pending on the same record", held back 35% of immediate changes. The rule now works per setting.
- Tests for "is it a finite number" passed a silent phaser. Tests that each setting and connection matters, that levels are sane, and that unrelated edits aren't heard caught all five broken versions.

**Watch the size.** Saving and reopening took 0.07 ms with 30 records and 722 ms with 5,000, because the test code copies and rescans everything. The real one mustn't.

## Build and test times

With 149 node files on the Mac:

| Change | Time |
|---|---|
| Check one edited node compiles | 0.3 s |
| Edit a node, all rules pass | 2.2–2.9 s |
| Edit the core, all rules pass | 1.8–2.2 s |
| Build everything from nothing | 8.3 s |

In aaw's sandbox image with 4 cores, with typical server and database libraries added:

| Step | One worker | Three at once | On the Mac |
|---|---|---|---|
| Install Rust | 7.4 s | 13.7–13.9 s | – |
| Audio headers and libraries | 3.3 s | 3.2–4.0 s | – |
| First build | 20.1 s | 19.0–22.4 s | 24.2 s |
| Rebuild after a core edit | 0.4 s | 0.4–0.5 s | 0.8 s |
| All 11 tests | 7.0 s | 7.0–7.1 s | 8.5 s |

- Two random-session tests took 5 of the 6 seconds of testing.
- A shared build cache (sccache) cut a first build to 4.1 s in the same folder and 7.6 s in another. aaw gives each worker its own storage, so sharing one would need a change to aaw. Worth it if first builds pass a minute.

## Real Mac audio, muted, 128 samples at a time

| Engine | Typical | Worst | Allowed |
|---|---|---|---|
| Test engine, 40 nodes | 55 µs | 64 µs | 2,667 µs |
| Test engine, 200 nodes | 244 µs | 326 µs | 2,667 µs |

## Notes as text

Haiku, Sonnet and Opus each did nine easy tasks once in three forms. All scored 9 out of 9.

| Form | Size of the answers |
|---|---|
| **One line per note** | 2.1–2.2 KB |
| JSON, counted in beats | 4.6–5.4 KB |
| JSON with bar and beat | 4.7–5.4 KB |

This shows all three work, not which is more accurate. A harder test is part of the build plan.

## The app window

Electron with GPU drawing scrolled a 2,000-clip timeline at 120 frames a second. The Mac's built-in web view gave 60 without a private setting. A test opens the app and takes a screenshot in 0.4 s. Electron takes 254 MB on disk, or 120 MB zipped. Details are in [app-measurements.md](app-measurements.md).

## Node files as they'll be written ([code](experiments/example-nodes/))

The two examples in [node-files.md](../node-files.md) build and pass their tests: 53 lines for the LFO and 51 for the compressor, tests included. Three deliberate faults, tried once by hand, were all noticed: an LFO that ignores jumps, an LFO that ignores a setting, and a compressor that ignores its trigger.

## The fuller node kit ([code](experiments/example-nodes/))

22 December 2026, in the sandbox. Six more nodes were added to those two: a saw, an envelope, a filter, a sampler, a limiter and a stutter, 49 to 76 lines each with tests. The LFO and compressor are now 54 and 56.

| Measured | Result |
|---|---|
| Edit one node, all tests pass | 0.6 s |
| Five stereo nodes, eight voices together, filter moved every sample | 12.3 ns per voice per sample |
| Of which: envelope, LFO, each saw, filter | 1.5, 0.2, 2.9, 4.8 ns |

This isn't comparable with the voice at the top of this page: that one was mono, on the Mac, and built for its processor.

**Twelve deliberate faults.** The tests noticed ten. A fill starting up to a block early, and a list value that did nothing, got past them. A check was added for each, and both are now noticed.

**What the review found** by writing two more nodes from the page alone. An echo worked first time. A granular player didn't: it had no recording to test with, and its random numbers changed when another note started. The LFO here added up beats and was 109 ms out after an hour. A reused filter or envelope still held the last note. The kit now answers each of these, with a ninth node, `grains`, and shared tests for a reused voice and for notes that disturb each other.

**Ten more faults** were tried against those tests, and one is refused by the build. The tests noticed seven of the other nine at first. The two misses came from the stand-in doing things the engine wouldn't, and were fixed. All 22 are now noticed. The voice above took 11.5 ns on the second run: the same, within what the sandbox varies.
