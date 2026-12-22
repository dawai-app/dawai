# Sources: agent tools, notation and hearing

Research, 22 December 2026, outside sources only. The tools dawai will have are in [agents.md](../agents.md).
Labels: **[measured]** = a source, or my test, measured it. **[reported]** = a maker says so. **[judgement]** = my inference.

## a. Tool surface

### Evidence

| Finding | Source | How far it transfers |
|---|---|---|
| 58 tools from five servers cost about 55K tokens before work starts. The commonest failures are wrong tool and wrong parameters. | [Anthropic, advanced tool use](https://www.anthropic.com/engineering/advanced-tool-use) [measured] | Well, to a server with many tools |
| Examples in tool definitions raised accuracy on complex parameters from 72% to 90%. | same | Strongly: note text is a complex parameter |
| Code that calls tools cut tokens 37% on complex research, with small accuracy gains. | same | Partly: helps bulk edits |
| Tools should combine steps, not wrap an API; a concise answer used about a third of the tokens. | [Anthropic, writing tools](https://www.anthropic.com/engineering/writing-tools-for-agents) | Strongly |
| Two tools (`search`, `execute`) cover Cloudflare's API in about 1,000 tokens, against 1.17 million with a tool per endpoint. | [Cloudflare](https://blog.cloudflare.com/code-mode-mcp/) [measured] | Token cost only; no accuracy result |
| Vercel replaced most tools with a shell over readable files: success 80% to 100%, 3.5 times faster, 37% fewer tokens. | [Vercel](https://vercel.com/blog/we-removed-80-percent-of-our-agents-tools) [measured] | Weakly: five queries, read-only analysis |

Existing music servers vary widely. The popular [ableton-mcp](https://github.com/ahujasid/ableton-mcp) had 118 tool declarations in its server file when I fetched it. [Producer Pal](https://producer-pal.org/features/tools), refined since early 2025, documents about 20 tools split by object and verb. It is the closest prior art, with the best design notes I found, but I found no comparative scores.

### Attacking the text tree

- **Repeated music breaks text matching.** Search/replace needs a unique anchor, and music repeats. [Copy-as-Decode](https://arxiv.org/pdf/2604.18170) found search/replace failures were almost all ambiguous anchors [search summary only]. My own test hit exactly this. *Fix: address by bar and beat, not by quoting.*
- **The coding evidence borrows a shell.** Agents do well with files because they have `grep` and `sed`; many MCP clients have neither. *Fix: `look` does search, ranges and outlines on the server.*
- **A performance is not a document.** "Launch at the next bar" is an event, not an edit. *Fix: a separate `cue`.*
- **Names and order move.** `tracks/3` goes stale when someone adds a track. *Fix: stable short ids, with names accepted when unique.*
- **Whole-tree reads flood the context.** *Fix: an outline by default, detail by path.*

What survives is one **readable tree as the shared map**, not a file to patch.

### What the protocol allows now

- **Rely on tools alone, answering in text.** Every tracked client supports tools; Codex support for resources, prompts and elicitation is not stated by OpenAI ([client tracker](https://nhimg.org/mcp-clients-support-tracker), secondary source). Resources can mirror the tree as a bonus.
- **The current MCP spec (2026-07-28) is stateless.** Protocol sessions are gone; servers needing state issue handles passed as normal arguments ([changelog](https://modelcontextprotocol.io/specification/2026-07-28/changelog.md)). So **an agent's identity, drafts and undo history cannot hang on the connection.** Give each agent its own address or credential, or have the first `look` issue a `me` handle.
- Claude Code can be woken by [channels](https://code.claude.com/docs/en/channels.md) (research preview) or [MCP events](https://code.claude.com/docs/en/mcp.md), but it stops responding after 20 unattended event responses. Treat both as extras; `look(wait)` needs only tools.
- By default Claude Code loads only tool names and server instructions at the start, cuts instructions at 4,096 characters, and moves text results over 25K tokens or 50,000 characters to a file ([docs](https://code.claude.com/docs/en/mcp.md)).

## b. Notation

### What is known

- On [ABC-Eval](https://arxiv.org/html/2509.23350v1) (1,086 items, seven models), GPT-5 scored 96.5% on basic syntax but 50.4% on predicting the next bar. The best error-detection F1 was 27 out of 100 [measured]. **Models read the symbols far better than they reason about the music**, so the server must do the counting and checking.
- [DECOMPOSER](https://www.alphaxiv.org/abs/2607.01849) turns MIDI into Strudel. It says frontier models often write readable programs that don't match the input. In building its dataset, automatic fixes for recurring mistakes, such as wrong sound names, corrected about 37% of programs from Claude Opus 4.6 [measured]. The same music has many Strudel spellings, so a piano-roll edit has no single way back into the text.
- [Producer Pal](https://producer-pal.org/features/midi-notation) already tried this. Its default for strong models is `bar|beat`; JSON is for coding agents and exact values. It calls JSON exact but verbose, and its own carried-over state "a footgun": one misplaced duration retimes everything after it [reported]. That argues for repeating values on every line.
- Models tend to do better in formats matching their training data ([Anthropic](https://www.anthropic.com/engineering/writing-tools-for-agents)). That favours ABC and JSON over an invented form, and is the best argument against one line per note. Note names, bar and beat, and `v96` are at least familiar pieces.

### Comparison against the needs

| | Off-grid time, velocity | Polyphony | One-note edit | Exact round trip | Size |
|---|---|---|---|---|---|
| ABC | Poor without extensions | Voices, chords | Hard: bar must still add up | No | Small |
| Strudel mini-notation | Possible, awkward | Good | Hard in repeated bars | No single form | Smallest when regular |
| JSON notes | Exact | Trivial | Easy | Yes | 1.4 to 3 times lines |
| Step grid | Poor | One row per sound | Easy, but counting columns | Only on the grid | Small for drums |
| MML | Weak; running state | Weak | Shifts later notes | No | Small |
| Humdrum | Strong for scores, weak for performance | Columns | Alignment-sensitive | Scores only | Medium |
| **Event lines** | Exact in ticks | Trivial | Easy, addressed | Yes | Medium |

I tested only Strudel, JSON and event lines; the other rows are [judgement] from each format's design.

### Small test: one model testing itself

**This is Claude Opus 5.6 answering its own tasks, once each, checked by parsers I also wrote.** It shows the forms are workable, not which is best across models. I wrote the exact targets too, so tasks 3 to 5 test transcription more than composition. The Strudel parser covers a small subset.

Each cell gives the result and tokens (`o200k` tokenizer, not Claude's).

| Task | Event lines | JSON notes | Strudel |
|---|---|---|---|
| 1. Syncopated F minor bass, 4 bars, velocities | pass, 223 | pass, 378 | pass, 212 |
| 2. Change one note in 8 bars | pass, 21 | pass, 42 | **failed**: anchor matched twice; full rewrite passed, 187 |
| 3. Fill: 16th-note snare crescendo, triplet toms | pass, 85 | pass, 199 | pass, 57 |
| 4. Two strummed chords, tick offsets | pass, 116 | pass, 167 | pass, 197 |
| 5. Four 2-bar chords | pass, 65 | pass, 210 | pass, 49 |

Task 1's three versions decoded to identical notes. Separately, 2,000 random off-grid polyphonic notes survived a round trip through event lines exactly. I did not test automation or per-note expression.

- **Accuracy did not separate the forms; editing and size did.**
- Strudel is smallest for regular music, but worst for loose timing and local edits. Bar comments would have avoided its failure.
- The tasks were too easy to expose errors in a strong model. Smaller models and 32-bar clips are the real test.

## c. Hearing

### Who can listen

- **Gemini API:** accepts audio, 32 tokens per second ([docs](https://ai.google.dev/gemini-api/docs/audio)).
- **OpenAI:** the current guide shows `gpt-6.3-astra` accepting audio, including music, at about 600 tokens per minute ([docs](https://developers.openai.com/api/docs/guides/audio-perception.md)).
- **Claude:** I found no mention of audio input in the [model overview](https://platform.claude.com/docs/en/about-claude/models/overview.md), and users [request it](https://claudeissues.com/issue/73566-feature-allow-claude-to-hear-and-process-audio). One report says Claude Code [claimed to perceive audio it could not hear](https://claudeissues.com/issue/32096-bug-read-tool-doesnt-support-audio-files-but-model-claims-to-perceive-audio-tona), so the report should say "measured, not listened to".
- **Through MCP:** the spec has an [audio content type](https://modelcontextprotocol.io/specification/2026-07-28/server/tools.md), and Gemini CLI has [code to pass it on](https://gitea.wit.com/jcarr/gemini-cli/commit/2778c7d851740631b4dbacf907b63db26a6e1816). I could not confirm it for Claude Code, Codex, Cursor or ChatGPT. **A model accepting audio does not mean its client forwards it.**

### Do they judge well?

- [SonicBench](https://arxiv.org/html/2601.11039v1): on basic properties such as pitch and loudness, people averaged 91%, the best model 72%, and about half the models were near chance [measured].
- [MixAgent](https://arxiv.org/html/2610.29093): an untrained audio model used as a mix critic made the mix *worse* on average; only 42 to 52% of its corrections helped. With a trained critic, numerical corrections beat verbal advice (error 1.75 against 2.09) [measured; small sets]. This supports exact feedback, but doesn't prove that raw meters make a general agent mix well.
- [Spectrogram pictures](https://arxiv.org/html/2411.12058v1): without examples GPT-4o got 27.5 to 35% on ten everyday sounds, and Claude 3.5 Sonnet about 22%. Labelled examples raised them to 70% and 56% [measured; 2024 models, not music]. A bare spectrogram is weak evidence; a labelled comparison may be better.

I found no controlled test showing that loudness, masking or chroma reports improve a general agent's music.

## d. Timing: what live tools do

- **Quantised launch.** Ableton clips wait for the [next chosen boundary](https://www.ableton.com/en/live-manual/12/launching-clips/); follow actions then choose what comes next. [Ableton Link](https://ableton.github.io/link/) aligns apps to a shared quantum.
- **Transitions over cycles.** TidalCycles can [start a pattern after N cycles, or morph across N](https://tidalcycles.org/docs/reference/transitions/).
- **Loops that outlive the edit.** Sonic Pi's [`live_loop`](https://sonic-pi.net/tutorial.html) keeps playing while its body is redefined.

**Limits of this research.** I read several papers only in part, and know those marked "search summary only" from a search summary alone. Client support comes partly from a secondary tracker, and changes monthly.
