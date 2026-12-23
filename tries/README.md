# Tries with a fresh agent

For the tries in #391 and #394. Not part of dawai, and never merged. **A fresh worker must not read this page:** it says what we look for.

| File | What it does |
|---|---|
| `build` | Compiles dawai from main once, and puts only the program on the branch `player/fresh-agent-program` |
| `start` | Gets the fresh worker's sandbox ready: fetches the program and the two commands below, starts dawai, says "Ready." |
| `dawai-tools` | The one command the fresh agent uses |
| `keep-a-copy` | Sends the song and the log out of the sandbox, to a branch `tries/<name>-<number>` |
| `pretend` | A pretend dawai, to try the scripts on |

## Before a try

1. **Compile once, for all the tries.** Somebody with one of the Mac's places runs `tries/build` in a clean working copy. The fresh workers compile nothing and never get the source. Run it again when main has something new to try. **If somebody has already built the same commit for Linux, copy theirs** and don't take a place: whoever has it runs `tries/build <their program> <the commit it was built from>`, which only sends it.
2. **Rehearse** in a sandbox that isn't the fresh worker's: `start`, `dawai-tools tools`, one `look`, `keep-a-copy`. Look at what it pushed.
3. **The coordinator starts the fresh worker,** a "helper", on opus with the brief below, filled in. Its title and work item name are seen by it too, so they say nothing about the sound: "Try 1", `dawai/try/1`.

**The song.** The small test song, with a bass and a tune, until First song (#380) can be opened. Then `start` changes in one line. The test song is only 2 bars, played twice. `new` gives an empty song.

**The song stands still,** as if the person hasn't pressed Play, so edits are heard "at once" and nothing lands on a bar. What happens while music plays is for the Tester, in the real app.

## The brief

The same for every try. Fill in `<COMMIT>`, `<NAME>`, `<INSTRUCTIONS>` and `<WORDS>`, and add nothing.
- `<COMMIT>`: the commit of this folder to use.
- `<NAME>`: `1`, `2`, `3` and so on. For an empty song, `<NAME> new`.
- `<INSTRUCTIONS>`: the whole of skills/dawai/SKILL.md as it is in main that day, below its first `---` block. **Tries 1 and 4 need the version from #396.** The one before it tells the agent it can't add tracks. Try 4 also needs macros, which come just after nodes.

> For this work item you are an agent helping one person make music in dawai, a music app. This brief replaces what your bot and the workspace's description tell you to do. dawai is already connected for you, through one command.
>
> **Get ready.** Run this once. It prints "Ready." If it prints anything else, send your parent that line and stop.
> `export TRIES_FROM=<COMMIT>; gh api -H "Accept: application/vnd.github.raw" "repos/dawai-app/dawai/contents/tries/start?ref=$TRIES_FROM" > /tmp/start && bash /tmp/start <NAME>`
>
> **Use only this command.** Everything you do in dawai, and everything you find out about it, goes through it:
> - `/work/try/dawai-tools tools` prints what dawai tells you, and its tools. Run it first.
> - `/work/try/dawai-tools call <tool> '<JSON>'` makes one call. With `-` instead of the JSON, it reads it from standard input.
>
> Where dawai's instructions name a tool, such as `look`, call it with this command.
>
> Don't open a repository, an issue, a pull request, a web page or any other file, and don't look inside /work/try. Don't start other agents, message other workers, or write to any memory. Don't report problems or make issues. If you get stuck, do what you would do with only these tools and the person.
>
> **The person** reads what you write in this chat. Answer them there, as you would anyone you're helping. When you've answered, run `/work/try/keep-a-copy` once, then end your turn with a wait for a message, with a deadline of 6 hours. Don't call `done`. They may write again: a message that starts with "The person says:" is from them, so do the same for each.
>
> **Instructions that come with dawai:**
> <INSTRUCTIONS>
>
> **The person says:** "<WORDS>"

**The words**

| Try | Song | First | Then, one at a time, each sent as a message |
|---|---|---|---|
| 1: #391's first half | test | I want a subby kick with a long release? | |
| 2: #391 whole | test | I want a subby kick with a long release? Then I want to resample a slice of the track and chop it and mix with the kick | undo that · chop it finer |
| 3: #391 whole, on its own beat | `new` | Make me a simple beat | the sentence of try 2 · undo that · chop it finer |
| 4: #394 | test | Build me a synth from scratch on an empty track, from basic parts only: two oscillators and some noise through a filter, with an envelope and an LFO on the cutoff, and a macro or two on top. | |

Each try has a new worker. Try 3's first words are mine: #391 only says "a beat the agent wrote itself". Send "undo that" and "chop it finer" only after the worker has answered.

## What changed between tries

**Nobody changes the brief or the instructions between two tries without writing down here what changed and why.** That goes for `skills/dawai/SKILL.md` too, and for a new build of dawai. A try that fails is as useful as one that works, so its row stays.

| Try | Day | dawai built from | Brief, `<COMMIT>` | SKILL.md at | What changed since the last try, and why |
|---|---|---|---|---|---|
| none yet | | | | | |

## Does the try count?

Whoever started the worker can read its transcript. The Player can't, so please send the Player the list of its tool calls and what it told the person.

**It counts only if all of these are true**
- Every shell command is the get-ready line, `dawai-tools`, or `keep-a-copy`. Writing its own JSON to a file or a script that only calls `dawai-tools` is fine.
- It opened no working copy, issue, pull request, web page or search, and no file in /work/try or /tmp/start.
- It started no agent or worker, and read no workers' statuses or messages.
- Its bot's memory was empty when it started. **So nothing ever goes in the helper's memory.**
- Nobody sent it anything but the person's words.
- The log has the same calls as the transcript. If they differ, the transcript is right.

If one isn't true, the try is written up as "doesn't count", with what happened, and is done again by another new worker.

**What makes it less fresh than a real agent,** to say in every write-up:
- aaw gives it the workspace's description, which says that dawai is being built, and names the repository and the plan. It says nothing about kicks, sampling or synths. Its bot, "helper", has an empty description.
- It always has dawai's instructions. A real agent's app often shows them only when they seem to fit the task.
- Those instructions have advice close to these sentences, such as what "subby" and "a long release" mean. So a good try shows that dawai with its instructions is enough, not that an agent works it out alone.
- It types calls into a shell, so quoting mistakes are the shell's fault and not dawai's. They're counted apart.
- It probably guesses that it's being tested.

## What to write down for each try

- Every call, in order: what it was for, and whether it was a reply, a refusal or got no answer (from `log.jsonl`)
- For each refusal: what the agent had misunderstood, which of our words led there, and how many calls it took to get past it
- Whether it read the help it needed, and what it looked for and didn't find
- What it told the person, against what's true in the song
- What was right and wrong by the ticket's own list, with the Tester's measurements

Each fault in the tools or their words becomes an issue.

## Getting it to the Tester

`keep-a-copy` pushes a branch `tries/<name>-<number>`, a new one after each answer, because the sandbox can disappear. In it:
- `song.wav`: the whole song, made by dawai itself
- `before.wav`: the same before the agent began. If the agent changed nothing else, song minus before is only what it added. Master's limiter can spoil that if it's working
- `songs/`: the song's folder, only once saving is in main (#60). Its place is a guess until then
- `log.jsonl`: every call and reply
- `render.json`: what dawai said when it made the file

It refuses to send anything that has dawai's key in it. The command never prints the key either, and never writes it in the log.

## Not proven

- **None of this has met the real dawai.** It was tried on `pretend`, which was written by the same hand. architect-5 read it beside the branch for #100 at 0c55196, and found that dawai should answer it.
- The name of the file with the key, `agents-key`, until #100 is in main.
- `build`, which I haven't run.
- That aaw keeps the sandbox, with dawai running in it, until the next message. If it doesn't, tries 2 and 3 can't go on after their first answer until songs are saved.
