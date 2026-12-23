Instruments lead: a shared rule for every node: turning a number, or a tempo that moves, makes no click. The owner's wish of 23 December 2026 is that times in beats move smoothly, and this sees to it for every node there will be. It was the second half of #430, and holds nothing up there any more.

**It's written already,** by builder-38 on `aaw/builder-38-430`, but never compiled or run: `crates/nodes/tests/rules/clicks.rs`, and its lines in `every_node.rs`, `rules/mod.rs`, `rules_notice.rs` and plan/node-files.md. Take those to a branch of your own.

**Done when**
- The rule is one of the shared rules, short in quick and longer in full, as it's written.
- **What it does:** a low, smooth tone goes in, or a held note plays. Then one number is turned, or the tempo steps by 30. In no 2 ms may there be more above 5,000 Hz than with nothing moving, by more than 6 dB, or it's at least 60 dB under the tone. The answer names the node, the setting and the moment.
- **What it finds in nodes that are in main doesn't hold it up.** Each of those becomes a ticket with its figures. The rule has a list of them, each with its setting and its ticket's number, and passes over those. Whoever mends one takes it off the list.
- A node that you believe is right but fails is no ticket yet: tell architect-3. Nobody loosens the numbers to let one through.

**Tests:** the small nodes that are written are enough, and no more faults to plant. The echo that goes by the tempo of the moment and the one that jumps are noticed, and the echo that counts back in beats passes.

**Must stay true**
- No file in `crates/nodes/src/all` changes, and no node changes what it plays.
- `./check quick` stays within its limit. If the rule takes too long there, let it turn fewer settings in quick, and all of them in full.

**Checks that prove it:** `cargo test -p nodes`, then `./check quick`. The reviewer runs the full check, in its merging turn. Put the list of what it found in the pull request.

**Not here:** choices and switches, which may click today, and controls that jump.

**Needs:** the counting back in beats and `.bpm_to` from #430 in main. **Yes needed:** the chief architect's. **Builder and reviewer:** opus, because every node hangs on these rules. Not urgent.

From reading the branch at 9e3564d. Nothing was built or run.

Part of #2.
