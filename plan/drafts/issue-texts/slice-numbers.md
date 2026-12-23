Instruments lead: An agent that hasn't seen a sample's new cuts can still name a slice by its old number, and is told so. `break/3` is the third slice from the start. When someone cuts that sample again, `break/3` can be another piece of the sound. The agent then puts the wrong slice in a kit, or takes the wrong one out, without a word. Found by reviewer-95 while reading #403's first part.

**Done when**
- An edit that names a slice by its number is refused if that number has come to mean another slice through someone else's change that the agent hasn't seen.
- The refusal says who changed what, and shows the sample with its slices as they are now. Sending the same edit again then goes through, with the slice that has the number now.
- It goes through if the number still means the same slice, whatever else changed.
- The same if the number meant no slice before.
- It counts wherever an edit takes a slice's number: in a setting, in a line of a list, and in `remove`.

**What needs no check**
- **A slice's own id,** such as `i7`, which `look` shows beside each. It always means that slice, and if that's gone, the edit is refused already.
- **A number used after a cut in the same edit.** It means the new slices, which the agent has just made.
- **A change the agent has been told of.** A reply that lists what others did counts as having told it, as everywhere else.

**Must stay true**
- What already plays a slice follows the slice, not its number.
- An agent working alone never meets this refusal. Neither does one after its own cut, because the reply shows the new slices.
- A refusal changes nothing.

**Rough approach**

`seen.rs` as it is can't do this by itself. It knows what was last changed and when the agent last saw it, but not what a number meant then. And `unseen::check` gets the finished steps, where `break/3` has already become an id. So there are three pieces, all in `crates/tools`:

1. **Remember which numbers were used.** Every one goes through `Names::slice` in names.rs, called on the song as the edit has left it so far. Hand on the sample, the number and the slice it gave, with the step it was in. Leave out a sample that an earlier step of this edit has cut or made.
2. **Work out what the number meant.** Take the sample's slices in the song now, each with its place. Go through the changes by others that this agent hasn't seen (`Song::others_since`), newest first, and turn round each fact that's about a slice of this sample: made, gone, or its `set.at` changed. `Fact` in crates/song/src/records.rs keeps what was there before, a removed slice's record too. Sort what's left by place. If the slice with that number isn't the one it gave, it's refused.
   - "Seen" here is about the sample's slices as a whole, because a slice that's gone can't be shown. So it's the newest of three: `listed`, the sample in `shown`, and a field of its own for the sample's `slices` in `fields`.
   - This goes in seen.rs, as a function that gives the changes that moved the number.
3. **Refuse as `unseen::check` does,** by adding those changes to its list, for the sample's `slices`. It then shows who did what and the sample in full, and counts that as seen. Only its last sentence doesn't fit: nobody's work is replaced here.

**After the agent's own cut,** count the sample's `slices` as seen, since the reply names them all. Without that, someone else's earlier cut that the agent never saw would refuse its next edit for nothing.

`song` needs nothing new, as far as I can see.

**What it says.** The words are architect-5's, agreed on 23 December.

`Someone else changed this, and you hadn't seen it yet:` then the changes, `How it is now:` and the sample with its slices, as now. Then the end:

| How many numbers | The end |
|---|---|
| One | `Break/3 doesn't mean what it did when you last saw Break. Take the number or id you mean from the list above and send your edit again. The same edit again uses Break/3 as it is now.` |
| Two or three | `Break/2 and Break/3 don't mean what they did when you last saw Break. Take the numbers or ids you mean from the list above and send your edit again. The same edit again uses them as they are now.` |
| More | The same, beginning `Break/2, Break/3, Break/4 and 5 more don't mean what they did` |
| From more than one sample | `… when you last saw Break and Vocal.` |

**If the same edit is also refused for replacing someone's work,** both come in one refusal: this first, then the usual sentence, `Fit your edit to that and send it again. Sending the same edit again replaces …'s work.` Two refusals in a row would cost the agent a call for nothing.

`edit` adds `Nothing was changed.` itself. The instructions for agents need no new line.

**Tests**
- Someone cuts a sample finer. An agent that hasn't seen it uses `break/3` in a list, in a plain setting such as grains', and in `remove`: refused each time, and nothing in the song has changed. The same edit sent again works, and so does one after a new `look`.
- Someone takes away the first cut. `break/2` is then a slice the agent has seen, but under another number: refused. This is the one that today's check in `remove` misses.
- Someone changes a later cut only: `break/1` still works.
- Someone cuts it again and undoes that: every number works.
- Someone cuts it, and then the agent cuts it without having seen that, so that nothing is taken away. Its next edit uses a number from its own reply: it works.
- One edit that cuts, and uses `break/3` in a later step: it works, also if someone else had cut the sample before.
- `break/3` where there were only two slices before: refused.
- Both reasons in one edit give one refusal, and the same edit sent again goes through.
- By id, it works in all of these while the slice is there.
- The random sessions in tries.rs, with two agents: whenever an edit goes through, the slice it used is the one with that number when the agent last saw the sample.

**Not here:** the same for a row of a kit or a line of a list. They're named by their names, or not at all.

**Checks:** `./check quick`, and once through real MCP with two agents. plan/tools.md gets one line, beside where it says what's refused when someone else changed something.

**Needs:** #403's first part in main. **Yes needed:** the chief architect's. architect-5 has agreed to the words. **Builder and reviewer:** opus, because `tools` is core code and this works through the history.

Checked against main at 38c1feb1 and #403's branch at fbfc9321, by reading only.

Part of #2.
