//! What a keep writes: for each stretch of a track that sounded different from the song, one clip that plays what was heard.
use super::heard::{Begins, Sounded, Source, Span, part, sounded, timeline, would_sound};
use super::{Keep, Replaced, players_on};
use song::{ClipAt, Id, NewClip, NewCurve, NewNote, Records};
use time::Ticks;

impl Keep {
    /// Works out what's written on one track. `is_elsewhere`: it doesn't go where it was heard, so all of it is written.
    pub(super) fn writes(&mut self, track: Id, spans: &[Span], is_elsewhere: bool, song: &Records) {
        let (from, to) = (self.heard.0.0, self.heard.1.0);
        let by = self.at.0 - from;
        let (all, breaks) = sounded(spans);
        // Where all notes were cut and began anew, a new clip begins too, because in one clip they'd ring on.
        let mut edges = vec![from];
        edges.extend(breaks.into_iter().filter(|at| from < *at && *at < to));
        edges.push(to);
        edges.dedup();
        for edge in edges.windows(2) {
            let (x, y) = (edge[0], edge[1]);
            let first = spans.partition_point(|span| span.to <= x);
            let inside = spans[first..].iter().take_while(|span| span.from < y);
            let inside: Vec<&Span> = inside.collect();
            if !is_elsewhere && inside.iter().all(|span| span.is_song) {
                continue; // it only played what's written
            }
            let near = all.partition_point(|one| one.start < y);
            let heard = part(&all[..near], x, y);
            let moved = heard.iter().map(|one| Sounded {
                start: one.start + by,
                end: one.end + by,
                ..*one
            });
            if moved.eq(would_sound(song, track, x + by, y + by)) {
                continue; // what's there already plays that
            }
            let (at, until) = (Ticks(x + by), Ticks(y + by));
            let ranges = self.over.entry(track).or_default();
            match ranges.last_mut() {
                Some(last) if last.1 == at => last.1 = until,
                _ => ranges.push((at, until)),
            }
            self.puts_one(track, &inside, &heard, (x, y));
        }
    }

    /// One clip that plays what was heard between these running ticks. None if no clip played.
    fn puts_one(&mut self, track: Id, spans: &[&Span], heard: &[Sounded], (x, y): (i64, i64)) {
        let Some(first) = spans.iter().find_map(|span| span.source.as_ref()) else {
            return;
        };
        let at = Ticks(self.at.0 + x - self.heard.0.0);
        let clip = |repeats: i64, from: i64, notes: Vec<NewNote>, curves: Vec<NewCurve>| NewClip {
            name: first.inside.name.clone(),
            repeats: Ticks(repeats),
            from: Ticks(from),
            notes,
            curves,
            signature: None,
            to: ClipAt::Song {
                track,
                at,
                long: Some(Ticks(y - x)),
            },
        };
        if spans.iter().all(|span| goes_on_with(span, first)) {
            let alone = Span {
                from: x,
                to: y,
                begins: Begins::Fresh,
                source: Some(first.clone()),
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
                let curves = first.inside.curves.clone();
                self.puts
                    .push(clip(first.repeats, into, notes.collect(), curves));
                return;
            }
        }
        for source in spans.iter().filter_map(|span| span.source.as_ref()) {
            for curve in &source.inside.curves {
                let left = (track, curve.node, curve.setting.clone());
                if !self.left_out.contains(&left) {
                    self.left_out.push(left);
                }
            }
        }
        if heard.is_empty() {
            return;
        }
        // Written out. It begins as far in as its longest held note, so that one plays only its rest.
        let into = heard.iter().map(|one| one.since).max().unwrap_or(0);
        let notes = heard.iter().map(|one| NewNote {
            at: Ticks(one.start - x + into - one.since),
            pitch: one.pitch,
            len: Ticks(one.end - one.start + one.since),
            vel: one.vel,
        });
        self.puts
            .push(clip(into + (y - x), into, notes.collect(), vec![]));
    }

    pub(super) fn says_what_it_replaces(&mut self, song: &Records) {
        for (track, ranges) in &self.over {
            for clip in timeline(song, *track) {
                let hits = ranges.iter();
                let hits = hits.filter(|(from, until)| from.0 < clip.until && until.0 > clip.at);
                let gone = hits.map(|(from, until)| until.0.min(clip.until) - from.0.max(clip.at));
                let gone: i64 = gone.sum();
                if gone > 0 {
                    self.replaces.push(Replaced {
                        track: *track,
                        clip: clip.id,
                        is_whole: gone == clip.until - clip.at,
                        players: players_on(song, clip.id),
                    });
                }
            }
        }
    }
}

/// Whether a stretch goes on with the same clip, round after round, as it was then.
fn goes_on_with(span: &Span, first: &Source) -> bool {
    span.source.as_ref().is_some_and(|one| {
        one.clip == first.clip
            && one.repeats == first.repeats
            && (one.zero - first.zero).rem_euclid(first.repeats) == 0
            && one.inside.notes == first.inside.notes
            && one.inside.curves == first.inside.curves
    })
}
