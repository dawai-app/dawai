Instruments lead: the shared rules try a node in use before they call a setting useless. Every node is held to them, and one of them says that each setting has to change something. But some settings only count in use: with a certain choice, with a sound on the trigger, while something moves another setting, or in a Notes box. Today a node like that fails though it's right. Three that come next need this: Delay (#497), Follow (#498) and Random (#499).

**A second, small thing comes with it, as a commit of its own:** a random number that belongs to a beat. Random needs it, and one full check is enough for both. It's at the end.

**Read first:** `crates/nodes/tests/rules/mod.rs`, `crates/nodes/tests/rules_notice.rs` and crates/nodes/AGENTS.md.

**Done when**

A setting or an input that does nothing gets more tries before it's called wrong, in this order. The first one in which it does something is enough.

| Try | How the node is set up |
|---|---|
| 1 | As today |
| 2 | In use: music on its trigger, if it takes one, and every other number that's `fast` moved by a slow wave, three times a second. If the node has choices, this is tried with each of them in turn |
| 3 | The same, in a Notes box with a note held for a beat, if the node can go in one |

- **This is for** `every_setting_matters`, `what_can_be_moved_moves` and `every_input_matters`.
- **The two plays that are compared are set up the same,** apart from the one thing that's tried. The setting that's tried is never moved by the slow wave. For the trigger, it's with music on it against nothing on it.
- **A setting that needs a choice has to say so.** If it only does something with certain choices, its help has to name one of them, such as "With Hit: how loud its trigger must be." If it does something in try 1, nothing is asked. Neither is it when the setting is that choice itself.
- **A setting that only counts in try 3 has to say so too:** its help has "in a Notes box" in it. Capitals don't matter.
- What only a trigger or a movement brings out needs no words. `find` already says that a node has a trigger.
- **No node takes longer to check than today,** because the tries after the first only run for what fails now.

**What it says when it's wrong**
- Nothing helps: the words of today, such as `idle does nothing`.
- The help is missing something: `threshold only does something with Hit, and its help doesn't say so`, or `follow only does something in a Notes box, and its help doesn't say so`.

**Rough approach:** one function that gives the setups in order, each with a word for what's special about it (a choice's name, or the box). The three rules ask it for the next one only when the last showed no difference. `base` stays as it is. How far the slow wave moves something can be what `what_can_be_moved_moves` uses today.

**Tests, in `rules_notice.rs`**

Small nodes that are right, would fail today, and now pass:
- one with two choices, and a number that only counts with the second, as its help says
- one that takes only a trigger, with a number that does nothing without it
- one with a number that only counts while another, `fast`, moves
- one with a switch that only counts for a note's pitch, in a box, as its help says

Small nodes that are wrong, and are noticed:
- a number that does nothing with any choice
- one that works with one choice, but whose help doesn't name it
- one that only counts in a Notes box, and doesn't say so
- a switch that does nothing in a box either
- a trigger that does nothing with any choice

Every node there that's caught today is still caught, with the same words.

**Must stay true**
- No node in main fails that passed, and none changes what it plays. No file in `crates/nodes/src` changes, and in `crates/kit` only what the random number needs.
- `./check quick` stays within its limit.

**Checks that prove it:** the tests above, and all nodes in main. Give the time that `cargo test -p nodes` takes before and after. Then `./check quick`. The reviewer runs the full check, in its merging turn.

plan/node-files.md says it in a line or two, where it lists the shared rules: when a setting is tried again, and what its help then has to say.

# The second commit: a random number that belongs to a count

`io.random_for` gives a number that depends on where the block falls. So the same beat gets another value when the song starts somewhere else, and bars heard by themselves differ from the whole song. builder-36 found it, and the chief architect agreed to this on #499.

**Done when**
- The kit has `io.random_at(v, count)`, with `count` an `i64`: a random number from -1 to 1 for one voice. The same node, note and count always give the same one, wherever the song was started, at any sample rate and however often it's asked.
- It takes nothing from what `random`, `random_for` and `noise` give. Those stay the same to the last bit.
- **What it says about itself:** it's for whatever counts by the song or the note, and `random_for` stays for everything else. A second number for the same count takes a count of its own, such as twice the count and one more.

**How:** `Io::seed` gets one more argument, the seed without the place, and `Io` keeps it. Outside a Notes box that's the node's own (`crates/engine/src/player.rs`, `io`). In a box it's `mix(node.seed, v.seed)` (`crates/engine/src/notes_box/eight.rs`), which already goes by the key and where the note is written. The number is `mix(mix(own, low half of count), high half)`, made into -1 to 1 as `random_for` does. The other calls of `seed` change with it: `crates/kit/src/tries/playing.rs`, `crates/kit/tests/notes_and_places.rs` and `crates/nodes/examples/hear.rs`. plan/node-files.md gets a line beside `io.random()`.

**Tests**
- The same beats give the same values from another start, also one in the middle of a block, and at 44,100, 48,000 and 96,000.
- In a box, a note that's started partway through gives what it gives when it's played whole.
- Two nodes differ, and so do two notes.
- Asking for one changes nothing in what `random_for` gives after it.
- Over 10,000 counts one after another, the average is near 0, and one value says nothing about the next.
- A count below 0 and one past 2^32 are fine.
- First song renders to the same bytes before and after: `cargo run --release -p dawai -- render --first-song --to <file.wav>`.

Put the place back into the seed, see the first test fail, and say so in the pull request.

# For both

**Not here:** the mark for a node that's late on purpose. Delay brings that.

**Needs:** nothing. **Yes needed:** the chief architect's, for the last commit of the two. They've agreed to both, on #394 and #499. **Builder and reviewer:** opus, because every node hangs on these rules.

Checked against main at 38c1feb, by reading. Nothing was run.

Part of #2.
