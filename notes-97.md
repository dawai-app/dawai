# How #97 is built (builder-29's working notes; delete before the pull request)

Answers from chief-architect-1 are in the last comment on #97. builder-33's side: crates/dawai/src/open_song.rs, `has_landed`.

## Way in (Remote, away from the audio thread)
- `change(plan, When::Now | When::At(sample since the player's start, delays not counted), afresh: which tracks) -> Result`
- `turn(node, setting, value)`, `tidy()`. Late plans are taken at the next block. It can say which sample each plan landed on.
- The Remote keeps `Described`: the last plan's nodes (clone; Sets and recordings are Arcs), cables by (from, to, into), time map, and what's leaving.
  It compares the new plan with that, so `Ready::new` gets "known" nodes and doesn't build their runner, round or slides again.
- `Swap { ready, at, moves: old place -> new place, gates old -> new, fades old -> new, turns: grouped by lateness, scores: grouped by lateness }`

## Structure
- Playing = where it is (place, out, sounds, triggers, movers) + `live: Option<Box<Live>>` (runner or box, round, slides, list, newest).
  A known node has live None in the new Ready; the swap puts the old one's there. `Mover`s leave `Moving`: they hold places in `outs`.
- Out: `now` swapped; `kept` swapped if as long, else copied.
- Structure changes at the start of the block with the moment. Settings and notes change by lateness: when a lateness's Place holds the moment,
  the player puts in that group's Sets (swapped, so the old ones stay in the Swap and go back with it).

## Moment inside a block
- `Place.turn: Option<(stretch, tick, sample)>`. Score: old one before it, `Event::Turn(sample)`, new one from there with afresh = false
  (true and Back first for a track that begins afresh). Right on a jump: the whole stretch is the new one's.
- Tempo changed: a second Course from (sample S, tick T), with the running tick going on; stretches say whose TimeMap they go by (up to 3).
  Not changed: the Course isn't touched.
- Numbers: `Slide::turn(sample, to)`: left = what's given now - gets(to), so a slide on its way (or one towards a coming step) goes on from there.
  Then all of `steps` are found again. Switch or choice: on the exact sample; a switch's fade by the same turn. In a box: `Each` turns too.
- Changed movers: the same turn at the start of the structural block, with `was.1` = the new `by`.

## Sounding notes
- `Score::ends_of(key, written in the song, at)`: in the pattern at `at - 1`, else in the pattern where it's written; then `goes_on`.
  None: let go and `cut` (also with The end). Ends before now: let go, `rings` kept. For voices, Legato's held notes and Newest.

## Leaving
- The new Ready is made of the plan + what's leaving (by place, not id: ids may come twice). Leaving things never make others later; a wait below 0 is 0.
- Removed cable, or one whose wait changed: stays with a fade to 0 over 5 ms. New cable: fades in only if its source, or anything before it, was sounding.
- A loop with the new cables: fade from the last sample instead (`tail`).
- On <-> off outside a box: crossfade with what goes round. Off -> on gets a new runner, so a failed node tries again. Failed stays off otherwise.
- Box with another patch (nodes, cables, on/off, entries that come, go or change recording; `voices` over its room): the old box leaves without a fade,
  hears new notes only to end voices (Mono, Legato, choke), until its voices are over. At most 4, then the oldest fades in 5 ms.
  Not a new patch: numbers, numbers in lists, an empty recording that's filled, the box's rows.
- The player says which leaving ones are over; until then the next swap carries them on. Both cases have to work.
- `turn` counts for the plan that plays and the one that waits. It never waits.

## Written so far (none of it built)
- place.rs (Way, Turns, Both, Stretch.new), score.rs (Scores, Turned, Ends), settings.rs (turn, hold, move_by, look_again), Slide::turn, voices end_by, Newest and NotesBox take Scores.
- Left: gates and fades, ready.rs (Described, known, leaving), remote.rs (change, turn, tidy), player.rs (the swap), old tests that call what changed, new tests, plan/core.md.

## Details settled 2026-12-23 07:00 (this wins over the above where they differ)
- `change(plan, when, afresh: &[usize])`: afresh = which of the plan's tracks begin afresh. A plan can also change with nothing landed (`OpenSong::loaded` gives None): dawai hands one over then too (builder-33, reviewer-86).
- known.rs: `Described { number, nodes: Vec<Known>, cables: Vec<KnownCable>, time }`. Known = plan::Node (Clone; holds emptied) + serial, box, track, all sets, held knobs, leaving, where it is in Ready.
- Pairs: outermost nodes with the same id, def and `on` (on <-> off is a fresh node, and the old one leaves: so no crossfade code of its own, and a failed one tries again).
  A box also needs the same patch: inner ids, defs, on, cables inside and out through controls (`leaves`), entries (ids, recordings, except None -> Some),
  no newly fast mover on an inner setting, and room for `voices`. Its inner nodes are put in the old order before wiring, so the places inside are the same.
- A paired node is a stub in the new Ready. The swap exchanges the whole Playing and puts back place, out, sounds, triggers, track. A box gets place, keys, beside, and for each inner node place, sounds[0], triggers[0].
- Movers hold places in `outs`, so they're always handed over where there are any; `move_by` jumps only if the cables really differ.
- Moving starts `fresh`: its first block begins at its value (also for new Chokes, which are made anew each time). A node's `fresh` is `first` for its Out.
- Ready.scores by track; Playing.track and was_track (None for a fresh node). A leaving box follows the track where its id is now, or an empty Score.
- Leaving = every old outermost node that isn't paired, with its cables. Its cables into what stays are kept with a fade, except a box whose id is still a box: rings, no fade, while the plan has that cable. Controls from it into what stays go at once (the setting slides).
  Lateness is worked out without cables from what leaves. If they'd close a loop, they go, and a fade's `tail` (last sample) takes their place.
- A new cable fades in if its source was sounding (paired, or fresh with something paired before it) and what it goes into isn't fresh. A cable whose wait changed is an old one leaving and a new one.
- Fades have a serial. The player says by a ring which leaving nodes and fades are over; the Remote leaves those out of the next plan. Not told yet: carried on, over or not.
- `turn`: the Remote sends it for every plan not taken yet and for the one playing (plan number + place). The player keeps the later ones (256) and puts them in after that plan's turns.
  `voices` never goes over the room there is.
- The old Swap (with the old Ready) is kept until the latest lateness has passed the moment; then `Way::over`, and back by the ring. The next plan waits for that.

- Written 2026-12-23 06:55 (never built): `Moving::begin_afresh`, `Gate::opens/shuts/is_there`, `Fade` (serial, gate, tail), `Gates` in `add_up` and `Around`, `Comes.fade`, `Ready.fades` (always empty so far).
- Written 2026-12-23 07:00 (never built): known.rs decides which nodes go on (`Patches::go_on`), with 7 tests. An inner cable's amount counts as a number, not as another patch
  (asked chief-architect-1; `Each` and the box's own movers then need a turn for it). `voices()` gives the room a box needs.
  chief-architect-1 said yes to that, and wants two tests: dragging an inner amount through many values under a held note makes no new patch and no click; one edit that changes an amount and adds a cable is one new patch.
- Written 2026-12-23 07:10 (never built): joined.rs (`Described::forget/join/add_old`, `Line`, `Fades`, `Known`) and wiring.rs on top of it. What leaves keeps its old waits and lateness, so no wait is ever below 0.
  The speakers are a line too (`to: None`, `Wiring.heard`). An old line that would close a loop is `cut`: its fade needs a tail from the old Out at the swap (`Wiring.fades`).
  When making boxes, set `Known.room` (0 until then). Tests of joined.rs are written too.
- Written 2026-12-23 07:20 (never built): ready.rs (`Ready::after(plan, rate, &mut Described)`, `Does::GoesOn(parts)`, `was`, `leaves`, `serial`, `track`, `tails`, `scores`). The branch does not compile until player.rs and remote.rs follow.
- Written 2026-12-23 07:45 (never built): the switch in player/changes.rs, player.rs, remote.rs (`change`, `turn`, `tidy`, `landed`, `When`). All of the first pull request's code is there now.
- Written 2026-12-23 08:00 (never built): tests changing.rs, leaving.rs, patches.rs, and the lines in plan/core.md.
  speed.rs times `change` and the block with the swap (200 tracks, 2,000 nodes).
  Random edits, knobs, notes and patches against a plain calculation: tests/random_changes.rs (60 sessions). Read through once as the compiler would.
  All of the first pull request is written. Next: `cargo check -p engine`, then the tests one file at a time. Tempo agreeing with the stage: one test here, the rest in the second pull request. Then the first build.

## Limits
- The swap by itself: 0.17 ms at worst on 200 tracks, 2,000 nodes. `change`: over 10 ms goes to chief-architect-1.

## For later tickets
- epic-lead-1, for #365 and #346: don't tie `Turn` (place.rs) to tempo changes for good. A jump and another stretch to go round will use it too. `Turn.then` can already hold any other `Course`; only `Way::turn` takes a `tempo` switch.

## Agreed with builder-35 (#331, #99), 2026-12-23
- dawai's song thread makes every `Player` and keeps its `Remote`. `mac` only plays the player it's handed, and keeps it when only the device changes. A new rate or a jump is a new player.
- Theirs: `mac`, and in dawai `Moves`, `play/pause/jump/start`, main.rs, and a wake-up about every 10 ms with one method that does `stage.play_to` and passes what landed to `has_landed`.
- Mine: `engine`, the body of `has_landed`, what `Heard` keeps of a plan, `tidy` in the wake-up, and later the 30 ms ahead in that method.
- They give me the count of samples asked of the current player with `fill`, the thrown-away `late()` ones included, its rate, and the stage's sample at its start. What's heard is song sample `count - late()`. A plan for `At(s)` has to arrive before the count reaches `s`, so the stage has to run 30 ms plus `late()` ahead of what's heard.
- Proposed to chief-architect-1 and epic-lead-1: the second pull request in two, 2a (plans handed over with `When::Now`) and 2b (30 ms ahead, one-second slide).

- Written 2026-12-23 (never built): notes of a late plan (`Scores::catch_up`, `Turns.since`, `Ready.played`), 4 tests in patches.rs.
  2a hands each plan over with `When::At(the sample its edit landed on)`. Plant: `before` always None; no limit; no `pass(at).start`; no shift of `ends`.
  A tempo change while playing may be left out only if dawai then starts a new player from the same place.
- The 50 ms are on top of `Ready::late` of the plan that plays (chief-architect-1). 2a: `When::At` gets the edit's sample in the player's own count,
  so the song's sample minus where the player started, with no delay taken off; what's heard is `late` behind that. Test 2a with a node that delays over 50 ms too.
  Plant: leave `late` out of the limit.
- 2a, from builder-35 (branch 331-speakers, on top of #377, crates/dawai/src/open_song.rs; not compiled yet 2026-12-23): `Heard` has `rate`, `since` (the stage's sample
  when the player began) and `by`, whose `samples()` is what the device was given of this player, without the `late()` thrown away in `start`.
  `wake()` runs about every 10 ms, before each request and each piece of the list: `play_to`, then `has_landed`. `tidy` and later the 30 ms go in there.
  So `When::At((landed - since) * rate / RATE)`; no `late()` in it. The player's count of `fill` is `samples()` + the first `late()` (add that to `Heard` in `start` for 2b), and up to a block more.
  A new rate: `wake()` calls `start` again from where it had got to, with the newest plan; `rate` and `since` are set again.
