# Sources: control signals and the engine

Desk research, 22 December 2026. What other tools do, and why. What dawai does with this is in [suggestions.md](suggestions.md). **[S]** means a source says it. **[I]** means it is my inference or judgement.

## a. One connection, two roles

| System | Rule when several sources meet |
|---|---|
| [CLAP](https://github.com/free-audio/clap/blob/main/include/clap/events.h) | Separate value and modulation events. "The value heard is: param_value + param_mod" [S] |
| [Web Audio](https://webaudio.github.io/web-audio-api/#computation-of-value) | Value or automation is the intrinsic value. Connected signals add, then clamp. Automation runs "as if there were no clamping". NaN falls back to the default [S] |
| [Bitwig automation](https://www.bitwig.com/userguide/latest/the_automation_editor_panel/) | Absolute first, then additive, then multiplicative [S] |
| [Tracktion](https://github.com/Tracktion/tracktion_engine/blob/develop/modules/tracktion_engine/model/automation/tracktion_AutomatableParameter.cpp) | An active curve replaces the stored value. By default modifiers sum in normalised space, then clamp [S] |
| [Vital](https://github.com/mtytel/vital/blob/main/src/synthesis/framework/synth_module.cpp) | Base plus sum, *then* the quadratic or exponential scale is applied [S] |
| [Ableton Live 12](https://www.ableton.com/en/live-manual/12/clip-envelopes/) | Automation sets the absolute value. Modulation can only influence it [S] |

Every one has a base and an offset. This is the best-supported finding here.

**What confuses users**

- **The rule changes by parameter.** In Live, transpose modulation adds, volume and send modulation is a percentage that can only reduce, and pan modulation shrinks as the knob leaves centre. The manual calls overlapping envelopes "[a potential source of confusion](https://www.ableton.com/en/live-manual/12/clip-envelopes/)" [S].
- **Takeover.** A macro-mapped parameter "[will appear disabled, since it hands over all control](https://www.ableton.com/en/live-manual/12/instrument-drum-and-effect-racks/)" [S]. [`live.remote~`](https://docs.cycling74.com/legacy/max8/refpages/live.remote~) disables the target's automation [S].
- Live 12's own devices [default to Modulation, with Remote Control as a toggle](https://www.ableton.com/en/live-manual/12/max-for-live-devices/) [S]: "add" and "set" under other names.
- In Bitwig, grabbing an automated knob overrides it until [automation is restored](https://www.bitwig.com/userguide/latest/automation/) [S].

**Which units**

- CLAP tells hosts to "[store modulation amount in plain value delta, not in percentage](https://github.com/free-audio/clap/blob/main/include/clap/ext/params.h)" [S]. A percentage changes meaning if the range later changes.
- Raw Hz does not match hearing: +200 Hz is huge at 100 Hz and tiny at 10 kHz. VCV uses [1 V/octave](https://vcvrack.com/manual/VoltageStandards) for frequency control [S].
- Adding dB *is* multiplying gain, which covers most multiplicative automation. Silence is the exception: the amplitude envelope should drive a VCA node's **linear** gain port.
- "+7 semitones" is easier for an agent to write and check than "+0.058". Percentage can be a display option.


## b. Voice and device scope

- **CLAP:** a voice receiving polyphonic modulation uses only that, and the amount "[will already include the monophonic signal](https://github.com/free-audio/clap/blob/main/include/clap/events.h)" [S].
- **Surge** [refuses](https://github.com/surge-synthesizer/surge/blob/main/src/common/SurgeSynthesizer.cpp) voice sources on non-voice targets, except aftertouch [S].
- **Vital** treats a connection as polyphonic [only if both ends are](https://github.com/mtytel/vital/blob/main/src/synthesis/synth_engine/sound_engine.cpp) [S].
- **Bitwig** has a per-voice toggle. For nested devices, polyphonic sources are "[usually made available as summed monophonic signals](https://www.bitwig.com/userguide/latest/the_unified_modulation_system/)" [S].

## c. Rates

| Engine | Choice [S] |
|---|---|
| [Surge XT](https://github.com/surge-synthesizer/surge/blob/main/src/common/CMakeLists.txt) | 32-sample block by default |
| [HISE](https://github.com/christophhart/HISE/blob/master/hi_tools/Macros.h) | Control raster of 8 samples; 1 for effect plug-ins |
| [Vital](https://github.com/mtytel/vital/blob/main/src/synthesis/synth_engine/sound_engine.cpp) | Promotes a source to audio rate if the destination supports it. [128-sample maximum](https://github.com/mtytel/vital/blob/main/src/synthesis/framework/common.h) |
| [Tracktion](https://github.com/Tracktion/tracktion_engine/blob/develop/modules/tracktion_engine/playback/graph/tracktion_PluginNode.cpp) | Optional fine-grain automation, sub-blocks of at least 128 |
| [Csound](https://csound.com/docs/manual/OrchKvar.html) | Works at k-rate internally, `ksmps` samples per pass |
| [Web Audio](https://webaudio.github.io/web-audio-api/#AudioParam) | Each parameter is a-rate or k-rate |
| [VCV Rack](https://vcvrack.com/manual/VoltageStandards) | Sample-rate cables, each adding one sample of delay |

**Where it is audible** [I, arithmetic]. At 48 kHz, 32 samples is 0.67 ms (1,500 updates a second); 64 is 1.33 ms (750).

- Held steps repeat at that rate, which is audible as zipper noise. Linear ramps remove most of it.
- Control signals carry at most half the update rate, so FM, ring modulation and fast filter modulation need audio rate.
- A 1 ms attack is one or two control points, so amplitude envelopes should be audio-rate.
- Block-quantised note starts jitter by up to 0.67 ms. That is small, but layered hits can comb.

## d. Cycles

- **Bitwig's Grid** removes the cable. Feedback needs a [Long Delay, minimum one block](https://bitwig.com/userguide/latest/special_connections) [S].
- **Web Audio** [mutes cycles without a DelayNode](https://webaudio.github.io/web-audio-api/#rendering-loop) and clamps that delay to at least one quantum [S].
- **SuperCollider's** [InFeedback](https://doc.sccode.org/Classes/InFeedback.html) reads one block late; its docs warn that execution order can become crucial [S].
- **Vital** uses [Feedback objects](https://github.com/mtytel/vital/blob/main/src/synthesis/framework/processor_router.cpp), read at block start and stored at block end [S].

## e. Changing the graph while it plays

- Tracktion gives new nodes the old graph. The wave node [finds its predecessor by ID, takes its state](https://github.com/Tracktion/tracktion_engine/blob/develop/modules/tracktion_engine/playback/graph/tracktion_WaveNode.cpp), and has a last-sample fade of up to 40 frames [S].
- FunDSP splits a network into front and back ends, [keeps state at commit, and can crossfade a replaced node](https://github.com/SamiPerttu/fundsp) [S].
- Firewheel [compiles a schedule and sends it by message](https://github.com/BillyDM/Firewheel/blob/main/DESIGN_DOC.md) [S].
- Rack [guards its engine with mutexes](https://github.com/VCVRack/Rack/blob/v2/src/engine/Engine.cpp) [S]. Do not copy that.

## f. Parallel rendering

**Not needed at the start; do not design it out.** Firewheel calls it a [non-goal](https://github.com/BillyDM/Firewheel/blob/main/DESIGN_DOC.md) because of complexity. Tracktion has a [lock-free multi-threaded player](https://github.com/Tracktion/tracktion_engine/blob/develop/modules/tracktion_graph/tracktion_graph/tracktion_LockFreeMultiThreadedNodePlayer.cpp) that takes an audio workgroup and can run serially [S].

- With only the system's audio thread there is [nothing to do](https://developer.apple.com/documentation/audiotoolbox/understanding-audio-workgroups): macOS joins it to the device workgroup [S]. Extra threads must [join it themselves](https://developer.apple.com/documentation/audiotoolbox/adding-parallel-real-time-threads-to-audio-workgroups) [S].
- Set `THREAD_TIME_CONSTRAINT_POLICY` *before* joining. Otherwise the join returns `EINVAL`, which Apple documents as "cancelled" ([REAPER's author](https://www.justinfrankel.org/?article=854), [JUCE forum](https://forum.juce.com/t/os-workgroup-join-consistently-returns-einval-cant-join-audio-workgroup/54240)) [S].
- REAPER's author found *medium* load worst, because sleeping threads drift to efficiency cores. QoS settings did not help [S, 2021].
- Field reports conflict: in that JUCE thread one developer saw *more* dropouts with a workgroup, another far fewer [S].
- Keep the join token per thread, and rejoin when the output device changes [I].

A GitHub code search found no workgroup support in cpal or `audio_thread_priority` (weak evidence). Expect a small hand-written FFI module.

Possible shape [I]: the plan lists device-sized tasks with dependency counts, and unordered tasks never share a scratch buffer. The serial executor runs them in order. Parallelise tracks, not voices.


## g. DSP made at runtime

| Option | Verdict |
|---|---|
| Patches of nodes | Core. Safe, inspectable and editable while playing |
| Small expression node | Yes, early. Covers shapers, odd curves and maths that would take 15 nodes |
| Cranelift | Realistic later. [Supports aarch64](https://docs.wasmtime.dev/stability-platform-support.html) [S]. [synfx-dsp-jit](https://docs.rs/crate/synfx-dsp-jit/latest) compiles off-thread for audio-thread use, but is GPL-3 and on Cranelift 0.103 (now 0.139): a reference only |
| WASM (Wasmtime) | Only if arbitrary *stateful* agent code is wanted. Sandboxed, but heavy |
| Faust | [Interpreter, LLVM and WASM backends compile in memory](https://faustdoc.grame.fr/manual/embedding/) [S] through a C/C++ library. A second, opaque patch model. Better used offline to make built-in nodes: it has a [Rust generator](https://github.com/grame-cncm/faust/tree/master/compiler/generator) |

A JIT in a hardened-runtime app needs the [`allow-jit` entitlement and `MAP_JIT`](https://developer.apple.com/documentation/apple-silicon/porting-just-in-time-compilers-to-apple-silicon) [S]. That is not a blocker.

**Expression node** [I]: arithmetic, comparisons, `select` and a fixed function list over named inputs. No loops, memory or state, so run time is bounded by length. Run one operation at a time over the 32-sample block to spread interpretation cost. The same intermediate form can feed Cranelift later.

The limit: patches cannot express new *sample-recursive* algorithms, such as a novel filter. Start with a rich built-in set.


## h. Rust building blocks (crates.io and GitHub, 22 Dec 2026)

| Need | Use | State |
|---|---|---|
| Device I/O | [cpal](https://github.com/RustAudio/cpal) behind your own thin trait | 0.18.2 (Aug 2026), very active. Next release has [breaking renames, duplex and xrun reporting](https://github.com/RustAudio/cpal/blob/master/CHANGELOG.md) |
| Direct CoreAudio, if needed | [objc2-core-audio](https://github.com/madsmtm/objc2) | 0.3.2 (Oct 2025), repository active |
| Thread messages | [rtrb](https://github.com/mgeier/rtrb) | 0.3.6 (Oct 2026) |
| Deferred free | Return ring over rtrb, or [basedrop](https://github.com/micahrj/basedrop) | basedrop 0.1.3 (Oct 2025), small, quiet |
| Decoding | [symphonia](https://github.com/pdeljanov/Symphonia) | 0.6.1 (Aug 2026). FLAC and MP3 "Excellent"; no HE-AAC. MPL-2.0 |
| Resampling files and devices | [rubato](https://github.com/HEnquist/rubato) | 5.1.1 (Dec 2026). `process_into_buffer` does not allocate. Write your own per-voice pitch interpolator |
| Realtime checks in tests | [rtsan-standalone](https://github.com/realtime-sanitizer/rtsan-standalone-rs) | 0.3.0 (Sep 2025), supports macOS. Rust nightly also has [built-in RTSan](https://doc.rust-lang.org/nightly/unstable-book/compiler-flags/sanitizer.html) |
| Cheap allocation guard | [assert_no_alloc](https://github.com/Windfisch/rust-assert-no-alloc) | Released 2021, last push 2023. Allocations only; easy to own |
| Whole engine | **Write it** | [Firewheel](https://github.com/BillyDM/Firewheel) 0.15 says it is *not* a complete DAW engine and is moving toward Bevy. FunDSP 0.23 is a good DSP reference |

Write yourselves: graph compiler, executor, port and connection model, voice allocator, node set. These *are* the product's primitives.


## Gaps

- Bitwig 6 may have dropped relative clip automation: a [KVR post](https://www.kvraudio.com/forum/viewtopic.php?p=9216687) says so, but the current guide documents it. Not settled.
- Reason and Pure Data were not covered; I found nothing on Bitwig's internal rates.
- "What confuses users" rests on Ableton's manual and design changes, not a survey of complaints.
- Sources were read at each project's current branch, so details may move.
