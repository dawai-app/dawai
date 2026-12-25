//! What a keep writes: for each stretch of a track that sounded different from the song, one clip that plays what was heard.
use super::heard::{Begins, Moving, Sounded, Source, Span, There, moving, part, sounded, timeline};
use super::{ItsPlayer, Keep, Replaced, players_on};
use song::{ClipAt, Id, NewClip, NewCurve, NewNote, Records};
use time::Ticks;

impl Keep {
    /// Works out what's written on one track. The stretches go on for a tick after the kept bars. `is_elsewhere`: it doesn't go
    /// where it was heard, so all of it is written.
    pub(super) fn writes(&mut self, track: Id, spans: &[Span], is_elsewhere: bool, song: &Records) {
        let (from, to) = (self.heard.0.0, self.heard.1.0);
        let by = self.at.0 - from;
        let (all, breaks) = sounded(spans);
        // Where all notes were cut and began anew, a new clip begins too, because in one clip they'd ring on.
        let mut edges = vec![from];
        edges.extend(breaks.into_iter().filter(|at| from < *at && *at < to));
        edges.push(to);
        edges.dedup();
        let mut on_the_song = There::on(song, track);
        // What the clips that stay play right before the kept bars and right after them, by the running tick.
        let mut stays = |at: i64| {
            let mut notes = sounded(&on_the_song.plays(at + by, at + by + 1)).0;
            notes
                .iter_mut()
                .for_each(|one| (one.start, one.end) = (one.start - by, one.end - by));
            notes
        };
        let (before, after) = (stays(from - 1), stays(to));
        for edge in edges.windows(2) {
            let (x, y) = (edge[0], edge[1]);
            let first = spans.partition_point(|span| span.to <= x);
            let inside = spans[first..].iter().take_while(|span| span.from < y);
            let inside: Vec<&Span> = inside.collect();
            if !is_elsewhere && inside.iter().all(|span| span.is_song) {
                continue; // it only played what's written
            }
            let near = all.partition_point(|one| one.start < y);
            let mut heard = part(&all[..near], x, y);
            // Whose notes these are.
            let gave = inside.iter().filter_map(|span| {
                let source = span.source.as_ref()?;
                let player = source.player?;
                let mut here =
                    { heard.iter() }.filter(|one| one.start < span.to && span.from < one.end);
                here.any(|one| source.has(one)).then_some(player)
            });
            let gave: Vec<Id> = gave.collect();
            // In two clips side by side the same note goes on. These are in the next one, and those that really went on.
            let next = if y == to { &after[..] } else { &all[near..] };
            let next = next.iter().take_while(|one| one.start == y);
            let next: Vec<&Sounded> = next.filter(|one| one.since > 0).collect();
            let over = |at: i64| {
                all[..near]
                    .iter()
                    .filter(move |one| one.start < at && at < one.end)
            };
            for one in &mut heard {
                let is_in = |notes: &[&Sounded]| notes.iter().any(|other| other.is_same_note(one));
                let is_let_go =
                    one.end == y && is_in(&next) && !over(y).any(|on| on.is_same_note(one));
                let is_hit_again = one.start == from
                    && before.iter().any(|other| other.is_same_note(one))
                    && !over(from).any(|on| on.is_same_note(one));
                if is_let_go && one.end - one.start > 1 {
                    one.end -= 1; // so it ends a tick before
                }
                if is_hit_again {
                    one.since += 1; // the one before stays as it is, so this is written a tick before, as another note
                }
            }
            heard.sort();
            let (at, until) = (x + by, y + by);
            let there = on_the_song.plays(at, until);
            let has_notes = heard.iter().map(|one| Sounded {
                start: one.start + by,
                end: one.end + by,
                ..*one
            });
            let has_notes = has_notes.eq(part(&sounded(&there).0, at, until));
            let there = moving(&there, (at, until), 0);
            if has_notes && there == moving(inside.iter().copied(), (x, y), by) {
                continue; // what's there already plays that
            }
            let (clip, lost) = makes_one(track, &inside, &heard, (x, y), by, song);
            for (node, setting) in lost {
                let left = (track, node, setting);
                if !self.left_out.contains(&left) {
                    self.left_out.push(left);
                }
            }
            if has_notes && there == curves_of(clip.as_ref(), (at, until)) {
                continue; // and what more was heard can't be kept
            }
            let (at, until) = (Ticks(at), Ticks(until));
            let ranges = self.over.entry(track).or_default();
            match ranges.last_mut() {
                Some(last) if last.1 == at => last.1 = until,
                _ => ranges.push((at, until)),
            }
            self.puts.extend(clip);
            self.gave.extend(gave);
        }
    }

    pub(super) fn says_what_it_replaces(&mut self, song: &Records) {
        for (track, ranges) in &self.over {
            for clip in timeline(song, *track) {
                let hits = ranges.iter();
                let hits = hits.filter(|(from, until)| from.0 < clip.until && until.0 > clip.at);
                let gone = hits.map(|(from, until)| until.0.min(clip.until) - from.0.max(clip.at));
                let gone: i64 = gone.sum();
                if gone > 0 {
                    let players = players_on(song, clip.id).into_iter();
                    let players = players.map(|player| ItsPlayer {
                        player,
                        is_kept: self.gave.contains(&player),
                    });
                    self.replaces.push(Replaced {
                        track: *track,
                        clip: clip.id,
                        is_whole: gone == clip.until - clip.at,
                        players: players.collect(),
                    });
                }
            }
        }
    }
}

/// One clip that plays what was heard between these running ticks, put this much later. None if nothing sounded. With it the
/// node and setting of each curve that can't be in it.
fn makes_one(
    track: Id,
    spans: &[&Span],
    heard: &[Sounded],
    (x, y): (i64, i64),
    by: i64,
    song: &Records,
) -> (Option<NewClip>, Vec<(Id, String)>) {
    let Some(first) = spans.iter().find_map(|span| span.source.as_ref()) else {
        return (None, vec![]);
    };
    let clip = |repeats: i64, from: i64, notes: Vec<NewNote>, curves: Vec<NewCurve>| NewClip {
        name: first.inside.name.clone(),
        repeats: Ticks(repeats),
        from: Ticks(from),
        notes,
        curves,
        signature: None,
        to: ClipAt::Song {
            track,
            at: Ticks(x + by),
            long: Some(Ticks(y - x)),
        },
    };
    if spans.iter().all(|span| goes_on_with(span, first)) {
        let alone = Span {
            from: x,
            to: y,
            begins: Begins::Fresh,
            lets_go: false,
            source: Some(first.clone()),
            under: None,
            is_song: true,
        };
        // One clip that repeated exactly stays one that goes round.
        if part(&sounded(&[alone]).0, x, y) == heard {
            let notes = first.inside.notes.iter().map(|note| NewNote {
                at: Ticks(note.at),
                pitch: note.pitch,
                len: Ticks(note.len),
                vel: note.vel,
            });
            let into = (x - first.zero).rem_euclid(first.repeats);
            let (curves, lost) = curves_on(track, &first.inside.curves, song);
            let clip = clip(first.repeats, into, notes.collect(), curves);
            return (Some(clip), lost);
        }
    }
    // Written out. It begins as far in as its longest held note, so that one plays only its rest.
    let into = heard.iter().map(|one| one.since).max().unwrap_or(0);
    let (curves, lost) = match &moving(spans.iter().copied(), (x, y), 0)[..] {
        // Only the notes differed, as they do with a player.
        [one] if (one.from, one.to) == (x, y) => {
            let (mut curves, lost) = curves_on(track, &one.curves, song);
            let from = Ticks((x - one.zero).rem_euclid(one.repeats));
            for curve in &mut curves {
                let points = song.curve_written_out(curve, Ticks(one.repeats), from, Ticks(y - x));
                curve.points = points.unwrap_or_default();
                for point in &mut curve.points {
                    point.at.0 += into;
                }
            }
            (curves, lost)
        }
        other => {
            let curves = other.iter().flat_map(|one| &one.curves);
            let lost = curves.map(|curve| (curve.node, curve.setting.clone()));
            (vec![], lost.collect())
        }
    };
    if heard.is_empty() && curves.is_empty() {
        return (None, lost);
    }
    let notes = heard.iter().map(|one| NewNote {
        at: Ticks(one.start - x + into - one.since),
        pitch: one.pitch,
        len: Ticks(one.end - one.start + one.since),
        vel: one.vel,
    });
    let clip = clip(into + (y - x), into, notes.collect(), curves);
    (Some(clip), lost)
}

/// The curves that have a place on this track, and the node and setting of each that has none.
fn curves_on(track: Id, curves: &[NewCurve], song: &Records) -> (Vec<NewCurve>, Vec<(Id, String)>) {
    let (mut all, mut lost) = (vec![], vec![]);
    for curve in curves {
        match song.curved_on(curve.node, &curve.setting, track) {
            Some(node) => all.push(NewCurve {
                node,
                ..curve.clone()
            }),
            None => lost.push((curve.node, curve.setting.clone())),
        }
    }
    (all, lost)
}

/// What moves settings in a clip that's written here.
fn curves_of(clip: Option<&NewClip>, (at, until): (i64, i64)) -> Vec<Moving> {
    let clip = clip.filter(|clip| !clip.curves.is_empty());
    let moving = clip.map(|clip| Moving {
        from: at,
        to: until,
        zero: (at - clip.from.0).rem_euclid(clip.repeats.0),
        repeats: clip.repeats.0,
        curves: clip.curves.clone(),
    });
    moving.into_iter().collect()
}

/// Whether a stretch goes on with the same clip, round after round, as it was then. The same loop of a player on the song does too,
/// unless a clip's automation went on under it: that goes round by itself.
fn goes_on_with(span: &Span, first: &Source) -> bool {
    span.under.is_none()
        && span.source.as_ref().is_some_and(|one| {
            one.clip == first.clip
                && one.repeats == first.repeats
                && (one.zero - first.zero).rem_euclid(first.repeats) == 0
                && one.inside.notes == first.inside.notes
                && one.inside.curves == first.inside.curves
        })
}
