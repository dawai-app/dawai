Reviewer: `edit` with `undo`, read at c45b54d (builder-30/104-undo, with builder-37/edit a70cc23 in it). By reading only: nothing built or run yet, so each fault below still needs its test to show it.

**To mend before it goes in**

1. **A wrong value in an edit of several steps can take the open song away** (`edit.rs` line 65-70, `Records::with`). The draft isn't checked by any rule, and the next step reads it. `{"steps": [{"set": {"song.signature": "4/3"}}, {"set": {"bass.level": -3}}]}`: step 1 puts 4/3 in the draft, then `Names::new` asks `stage::time_map`, which says `expect("a valid song has a valid tempo and signature")` and panics on the song's thread. `owner.rs` then stops all changes until dawai is opened again. Alone, the same step is refused properly.
   The same way: `0/4`; `tempo@1.at` or `signature@1.at` set to `5|1` (nothing left at the start); a tempo moved onto another; and a clip's own signature `4/3` with a later step about that clip (`Bars::counted`).
   Wanted: refuse it in the step that did it, by name ("Step 1: "4/3" can't be song.signature. ..."). Checking the value in `values::signature` isn't enough by itself, because of the moves. What makes it safe is one check of the draft's tempos and signatures after each step, before anything reads it. "Two tempos changing places" in one edit may then be refused, which is fine.
   Also, `for` has no upper limit in the draft, so `from.0 + long.0` in `in_the_way` and `at_place` can overflow: a panic in a debug build.
   Tests: each of these as the first of two steps, through the real tool, and the song still answers after it.

2. **`say` is kept just as it comes** (`heard::ask`). It's the change's title for everybody.
   - Over 3,000 characters: `news` in `look` can't fit that change, lists none and doesn't move on. Every later look by every other agent says "1 more change, which your next look goes on with", for ever, and hides all newer changes.
   - With a line break, it can look like another line of the log, such as "#99 the person: ...".
   - `""` or spaces: the change has no title at all, instead of dawai's own.
   Wanted, in `heard::ask`: one line, trimmed, nothing if it's empty, cut at 200 characters as dawai's own titles are. And `news` should always list at least one change, cut if need be.

3. **Notes are compared each with each** (`edit/notes.rs`, `read` and `is_written`). A message can be 4 MB, which is some 400,000 short notes, so about 80 thousand million comparisons on the thread that has the song. Everybody waits, and so do landings. Wanted: a set for both, and a limit on the notes in one edit, with a refusal that says it. Time the biggest one allowed.

4. **`undo`'s refusal uses the agent's own title for a change.** Ticket #104 says dawai's: "`title`, not `shown_title`". `because` uses `title_of`, which is `shown_title`. So it says "#418 Fern: a bit warmer", and the agent can't tell what's in its way.

5. **`undo`'s refusal can count something as seen that it never told** (`has_shown`). A cause without a field marks the whole record as seen up to now. Example: Juniper adds a clip, Robin adds a note to it (#5), Fern changes that note's velocity (#6). Undoing the clip names only #5, and then Juniper can overwrite Fern's velocity without being told. Wanted: count only what the line named, up to that change's number.

**Small**

6. **A refusal repeats all of what was sent:** a note's line, a value, a name. Those can be any length, and a reply is to stay under 8,000 characters. Cut what's quoted, as `step.rs` does at 40, or cut every reply in one place (`mcp.rs`).
7. `undo.rs` line 93 passes the song's words on without `plain`.

**Looked at and fine:** a refused edit changes nothing, also when the song's own rules refuse it; two clips can change places; a clip made and removed in one edit; two notes at one start and pitch can't exist, so `are` leaves none behind; `undo`'s ordinary reply can't get long (a title and ten lines, 200 characters each); undoing somebody else's change is refused; a clip with the same name that somebody else put there since counts as unseen.

**To try once there's a place:** all of the above over the real connection; random edits and undos by three agents and a person beside a simple model; which step gets the blame when two touch one clip; more than ten unseen changes; that "Undo #N first" always names a later change than the one asked for, and works; 50 steps on a big song, timed.
