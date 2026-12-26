//! The loops that play now, again and again, for measuring what's playing now. A player isn't asked for another loop by that:
//! what it gives next is for when it's heard.
use super::rounds::Round;
use super::{Loop, On};
use crate::playing_now::Passes;
use crate::taken::Taker;
use crate::{OnTrack, Stage};
use song::Id;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use time::Ticks;
use translator::{ByPlayer, Given, InLoop, InLoops, IsSet, Note};

/// What one loop does from one place to another, by the clock that they count: where each time round begins, where it's first
/// heard, and where it ends.
fn again(from: Ticks, long: Ticks, (first, end): (Ticks, Ticks)) -> Vec<(Ticks, Ticks, Ticks)> {
    let mut all = vec![];
    let mut at = from.0 + (first.0 - from.0).div_euclid(long.0) * long.0;
    while at < end.0 {
        let over = Ticks((at + long.0).min(end.0));
        all.push((Ticks(at), Ticks(at).max(first), over));
        at += long.0;
    }
    all
}

/// Those that begin before it's cut off.
fn until(notes: &Arc<[Note]>, long: Ticks, cut: Ticks) -> Arc<[Note]> {
    match cut < long {
        true => notes.iter().filter(|note| note.at < cut).copied().collect(),
        false => notes.clone(),
    }
}

impl Stage {
    /// Where this loop's player is heard, by the running clock of whoever plays these passes, and where its loop begins by that.
    fn heard_in(&self, player: Id, round: Round, passes: &Passes) -> Vec<(Ticks, (Ticks, Ticks))> {
        if round.is_launched {
            let clip = self
                .clip_of(player)
                .and_then(|clip| self.plays_at_any_length(clip));
            let began = clip.map_or(0, |plays| plays.from - passes.began.0).max(0);
            let from = Ticks(round.from.0 - passes.began.0);
            return vec![(from, (Ticks(began), passes.to))];
        }
        // It begins anew wherever the song goes back.
        let clip = match self.on(player) {
            Some(On::Clip(clip)) => self.plays_at_any_length(clip),
            _ => None,
        };
        let each = passes.each.iter().filter_map(|&(first, end, more)| {
            let (mut first, mut end) = (first.0, end.0);
            if let Some(plays) = &clip {
                (first, end) = (first.max(plays.from), end.min(plays.to));
            }
            let there = (Ticks(first + more), Ticks(end + more));
            (first < end).then_some((Ticks(round.from.0 + more), there))
        });
        each.collect()
    }

    /// For each track that a player gives notes for now, those of the loop that plays, for as long as these passes are.
    pub(crate) fn loops_repeated(&self, passes: &Passes) -> HashMap<Id, ByPlayer> {
        let each = self.loops_now().into_iter().map(|(track, one)| {
            let Loop {
                player,
                round,
                notes,
                ..
            } = one;
            let is_launched = matches!(self.on_tracks.of(track), OnTrack::Clip { .. });
            let heard = match is_launched {
                true => self.heard_in(player, round, passes),
                // The track goes by the song, and what's there is the same each time the song comes by.
                false => {
                    let mut heard = passes.all_there_is();
                    if let Some(plays) = self
                        .clip_of(player)
                        .and_then(|clip| self.plays_at_any_length(clip))
                    {
                        heard.0 = heard.0.max(Ticks(plays.from));
                        heard.1 = heard.1.min(Ticks(plays.to));
                    }
                    vec![(round.from, heard)]
                }
            };
            let loops = heard
                .into_iter()
                .flat_map(|(from, there)| again(from, round.long, there));
            let given = loops.map(|(from, begins, over)| {
                let long = Ticks(over.0 - from.0);
                Given {
                    clip: None,
                    from,
                    long,
                    begins,
                    notes: until(&notes, round.long, long),
                }
            });
            let given = given.collect();
            (
                track,
                ByPlayer {
                    over: Ticks(0),
                    given,
                },
            )
        });
        each.collect()
    }

    /// The same for each setting that a player moves.
    pub(crate) fn settings_repeated(&self, passes: &Passes) -> BTreeMap<(Id, String), InLoops> {
        let mut all = BTreeMap::new();
        for ((node, setting), line) in &self.taken.0 {
            let line = self.in_force(line);
            let Taker::Player { player } = line.by else {
                continue;
            };
            let Some(IsSet::Loop { long, points, .. }) = self.is_set((*node, setting), line) else {
                continue;
            };
            let runs = self.players.runs.get(&player);
            let Some(round) = runs.and_then(|runs| Some(runs.now.as_ref()?.round)) else {
                continue;
            };
            // What an older loop left goes on no further than that one did: then it stays.
            if long != round.long {
                continue;
            }
            let heard = self.heard_in(player, round, passes);
            let loops = heard
                .into_iter()
                .flat_map(|(from, there)| again(from, round.long, there));
            let each: Vec<InLoop> = loops
                .map(|(from, _, over)| InLoop {
                    from,
                    long: Ticks(over.0 - from.0),
                    points: points.clone(),
                })
                .collect();
            if each.is_empty() {
                continue;
            }
            // Until the first one it stays where it is at the beginning.
            let loops = InLoops {
                is_launched: true,
                begins: Ticks(0),
                each,
            };
            all.insert((*node, setting.clone()), loops);
        }
        all
    }

    /// The running players whose loop is repeated by that.
    pub(crate) fn players_repeated(&self) -> Vec<Id> {
        let gives = self.loops_now();
        let mut all: Vec<Id> = gives.values().map(|one| one.player).collect();
        all.extend(
            self.taken
                .0
                .values()
                .filter_map(|line| match self.in_force(line).by {
                    Taker::Player { player } => Some(player),
                    _ => None,
                }),
        );
        all.retain(|player| {
            self.players
                .runs
                .get(player)
                .is_some_and(|runs| runs.now.is_some())
        });
        all.sort_unstable();
        all.dedup();
        all
    }
}

#[test]
fn a_loop_is_cut_where_the_song_goes_back() {
    let t = |all: &[(i64, i64, i64)]| -> Vec<_> {
        all.iter()
            .map(|&(a, b, c)| (Ticks(a), Ticks(b), Ticks(c)))
            .collect()
    };
    let got = again(Ticks(100), Ticks(40), (Ticks(10), Ticks(75)));
    assert_eq!(got, t(&[(-20, 10, 20), (20, 20, 60), (60, 60, 75)]));
}
