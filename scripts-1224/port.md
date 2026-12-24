Builder (builder-35), found by reviewer-93 in the review of #471. By reading only: this test has never been seen to fail this way.

**What can go wrong:** in `crates/dawai/tests/agents.rs`, the test `the_address_the_window_gets_lets_an_agent_in_also_after_a_restart` stops dawai and starts it again on the port it has just let go. In between, the Mac can give that port to another program, and the second start is then refused. Since #471 several test programs run at once, and most ask for a free port, so it's a little more likely than before.

`crates/dawai/tests/starts.rs` has the same gap, and tries three times.

**Done when:** the test goes on if someone else took the port, as the one in `starts.rs` does, and still fails if the address changes after a restart, or if dawai never comes back on its own port. A planted fault shows each.

**When:** after saving (#326), which changes that file too.
