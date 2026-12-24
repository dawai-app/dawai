Builder-33: the shape I'd build for private tries, before I write any code. From reading main at 88f133b4; nothing has been run. chief-architect-1 decides the shape, architect-5 the words.

## What a try is
- **A name, and a list of edits. Each edit is kept as the plain steps it became** (`song::Step`, with the ids it was given), not as the text the agent sent. So a new track has the same id in the try and in the song afterwards, and nothing means something else because someone renamed the bass. plan/song-format.md already lets tries take ids from the song's count.
- **It's worked out again at every call** that uses it, on the song as it is then: `Song::as_if_all(edits)`, next to `as_if`. It does each edit by `edit`'s own rules, one after the other, copies the records and puts everything back. **An edit that no longer fits is left out whole, and the reply says which and why.** It stays in the list, because it may fit again. No clock and no listening for changes is needed.
- **Kept beside `Seen`:** a type of `tools`, one for each agent, that `OpenSong` only holds. The stage never hears of a try, so it can't change what plays. This differs from plan/core.md, whose table has tries in the stage; I'd change that line. Tries are gone when dawai closes or another song is opened.

## The calls
| Call | What it does |
|---|---|
| `edit` with `try` and `steps` | Puts the steps together on top of the try, checks them as `edit` does, and adds them as one more edit. Makes the try if there's none |
| `edit` with `apply` | All its edits' steps, in order, through `Stage::edit` once. So it's one number, one undo, and lands by `when`. Before that, the same look at what others changed as for any edit. If one of its edits doesn't fit, or the song refuses, nothing happens and the try is kept |
| `edit` with `drop` | Throws it away |
| `undo` with `try` | Takes back its last edit. After the first one the try is gone |
| `hear` with `try` | The way of `steps` (#533), with the try's song. Both together: the steps on top of the try |
| `look` with `try` and `at` | Those things as they are in the try. It doesn't count as having seen what others did, so `apply` may be refused once more than needed, and never once too little |
| `look` with `try` alone | Its edits, a line each, and which don't fit now |

## Left out at first, and refused with words
- Steps that take slow work or bring in a recording: `render`, sound files, cutting at hits.
- `when` together with `try`, because nothing in a try lands.
- The window seeing that an agent has a try. That's a message and a place on the screen, so I'd make it a ticket of its own.

## Limits
8 tries for each agent, and 5,000 plain steps in one try. The song's thread is held for as long as an edit of that size takes. I'd measure that with 200 tracks and lower the limit if it's too long.

## What proves it
- Random sessions: edits in a try, and by others in between. Applying gives the same song as making the same steps directly. Before that, the song, its log, what's waiting and what plays are as if there were no try.
- A person deletes a track that a try works on: `apply` is refused, and the track stays gone.
- Two agents with a try of the same name.
- Planted faults: the `put_back` left out, the look at what others changed left out of `apply`, a left-out edit not reported.

## To decide, chief-architect-1
1. `tools` and `OpenSong` instead of the stage. **I'd do that.**
2. An edit that no longer fits is left out whole and reported, and `apply` is refused until it's taken back or fits. **I'd do that.** The other way is to refuse every call on such a try. Then an agent whose first of five edits stopped fitting could do nothing but take back all five.
3. `apply` as one `Stage::edit` with all steps in order. A few rules look at the change itself, such as a track's own node that's removed and made again. So one big change could be refused where the edits one by one weren't. Then the agent gets that refusal and the try is kept. The random sessions would show how often.

Two pull requests: first `edit` and `undo` with the line in `look`'s outline, then `hear` and `look` with `try`.
