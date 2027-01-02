//! What people and agents ask the stage, and what it says back.
use crate::{Ended, Loops, Place, When, Yours};
use song::{By, Deed, Fact, Id, MovedBars, Who};
use std::sync::Arc;
use time::{BarBeat, Ticks};

/// Who asks for something, and when it should land.
#[derive(Clone, Debug)]
pub struct Ask {
    pub by: By,
    /// A person's change never waits for anyone else's.
    pub person: bool,
    /// Without one, a person's lands now and an agent's on the next bar.
    pub when: Option<When>,
    /// The name of the group an edit is part of.
    pub group: Option<String>,
    /// The clips it cuts in two, each with the new clip that's its other part: [`song::Outcome::cut`]. What waits on such a clip
    /// has to land before the cut or with it, because the new part has it already.
    pub cuts: Vec<(Id, Id)>,
    /// The settings that a keep writes automation for and that stay where they are: [`Keep::stay`](crate::Keep::stay).
    pub holds: Vec<(Id, String)>,
    /// A player that stops at the same moment, once the edit is made. If the edit changes nothing, the player isn't stopped.
    pub ends: Option<Id>,
    /// Everything that group has done is taken back first, in the same change. Without a group it means nothing.
    pub again: bool,
    /// The one larger action that an edit is, if it's nothing else, for its title.
    pub deed: Option<Deed>,
    /// The bars that an edit puts into the song or takes out: [`song::Outcome::moved_bars`]. They're only handed to the song.
    pub moved_bars: Vec<MovedBars>,
}

impl Ask {
    pub fn person(by: By) -> Ask {
        Ask {
            by,
            person: true,
            when: None,
            group: None,
            cuts: vec![],
            holds: vec![],
            ends: None,
            again: false,
            deed: None,
            moved_bars: vec![],
        }
    }

    pub fn agent(by: By) -> Ask {
        Ask {
            person: false,
            ..Ask::person(by)
        }
    }

    pub fn at(self, when: When) -> Ask {
        Ask {
            when: Some(when),
            ..self
        }
    }

    pub fn in_group(self, name: &str) -> Ask {
        Ask {
            group: Some(name.into()),
            ..self
        }
    }

    pub fn cutting(self, cuts: &[(Id, Id)]) -> Ask {
        Ask {
            cuts: cuts.to_vec(),
            ..self
        }
    }

    pub fn holding<'a>(self, holds: impl Iterator<Item = &'a (Id, String)>) -> Ask {
        Ask {
            holds: holds.cloned().collect(),
            ..self
        }
    }

    /// For "Keep as notes": see [`Stage::notes_to_keep`](crate::Stage::notes_to_keep).
    pub fn ending(self, player: Id) -> Ask {
        Ask {
            ends: Some(player),
            ..self
        }
    }

    /// Starts its group again: see [`Song::edit_again`](song::Song::edit_again).
    pub fn again(self) -> Ask {
        Ask {
            again: true,
            ..self
        }
    }

    pub(crate) fn moment(&self) -> When {
        let usual = if self.person { When::Now } else { When::Bar };
        self.when.unwrap_or(usual)
    }
}

/// How long something goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Long {
    /// To that many bar lines further. How long that is, is worked out when it begins.
    Bars(u32),
    Ticks(Ticks),
}

/// One thing a cue does. It's data, so what's still to come can be shown, and taken back.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Plays from there, or else from where the song is. While it plays already, going there is a jump.
    Play { from: Option<Ticks> },
    /// The song stands still.
    Stop,
    /// This clip plays from its beginning on its track, round and round, in the place of whatever the track played.
    Launch { clip: Id },
    /// Nothing plays on this track.
    Silence { track: Id },
    /// This track follows the timeline again, or every track if none is named.
    Back { track: Option<Id> },
    /// Only this track is heard, with the others that are soloed. It keeps what it sends to, and what's sent to it.
    Solo { track: Id },
    /// This track isn't soloed any more, whoever did that, or none is if none is named.
    Unsolo { track: Option<Id> },
    /// This setting is the song's again: its curves move it, or else it's what's stored.
    GiveBack { node: Id, setting: String },
    /// The same for every setting that has a curve and isn't moved by it now, on this track or in the whole song. While a hand
    /// is on one, it's left out.
    AutomationOn { track: Option<Id> },
    /// This setting goes evenly from where it is to there, in its own unit, and stays there. It begins after everything else that
    /// happens at its moment.
    Ramp {
        node: Id,
        setting: String,
        to: f64,
        over: Long,
    },
    /// The ramp on this setting ends where it is now.
    EndRamp { node: Id, setting: String },
    /// The tempo goes evenly from where it is to there, in quarter notes a minute, and stays there. It takes at least as long as
    /// a hand's move, also with no length. It's never in the song, and it begins after everything else of its moment.
    RampTempo { to: f64, over: Long },
    /// The ramp on the tempo ends where it is now.
    EndTempoRamp,
    /// The song's own tempos count again.
    GiveTempoBack,
    /// What this player gives is heard in place of what's written, once its first run has worked. If it runs already it starts
    /// again, and another on the same clip or setting stops.
    StartPlayer { player: Id },
    /// What's written in its clip is heard again, from here on.
    EndPlayer { player: Id },
    /// Some bars go round, or no more. If the song plays elsewhere then, it goes to the first. If it stands still it stays there.
    Loop(Loops),
    /// This node begins anew if it has failed, or everything on this track that has. Whoever plays the song knows which those are.
    Restart { node: Id },
}

/// A cue that wants a node to begin anew, or what has failed on a track.
#[derive(Clone, Debug, PartialEq)]
pub struct Restart {
    pub number: u64,
    pub who: Who,
    pub node: Id,
}

/// The song started, stopped or went elsewhere at this moment, and this is how it is since. What plays it has to follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turn {
    pub is_playing: bool,
    /// Where in the song.
    pub at: Ticks,
}

/// What landed at one moment, all on the same sample and before that moment's notes.
#[derive(Clone, Debug, PartialEq)]
pub struct Landed {
    pub at: Place,
    /// In the order they were made, including those that came forward.
    pub edits: Vec<u64>,
    pub cues: Vec<u64>,
    /// What this did to the sounding copy.
    pub facts: Vec<Fact>,
    /// If a cue changed the song's course. Everything else here landed before that.
    pub turn: Option<Turn>,
    /// Whose cue stopped the song, if it did.
    pub stopped_by: Option<Who>,
    /// What goes round is another from here on, or nothing. If the song stays where it is, there's no `turn`. What plays it
    /// has to follow this too.
    pub goes_round: bool,
    /// The tracks that play something else from here on. They begin afresh: nothing of what they played before goes on.
    pub afresh: Vec<Id>,
    /// The tracks on which a player's next loop begins or its last one is over. What has begun rings out as it would have.
    pub loops: Vec<Id>,
    /// The settings that something else sets from here on: given back to the song, or on a ramp that begins or ends here.
    pub settings: Vec<(Id, String)>,
    /// What wants to begin anew from here on.
    pub restarts: Vec<Restart>,
    /// Other tracks are soloed from here on, or none. What plays the song shuts and opens cables by it.
    pub solo: bool,
}

impl Landed {
    pub(crate) fn nothing(at: Place) -> Landed {
        Landed {
            at,
            edits: vec![],
            cues: vec![],
            facts: vec![],
            turn: None,
            stopped_by: None,
            goes_round: false,
            afresh: vec![],
            loops: vec![],
            settings: vec![],
            restarts: vec![],
            solo: false,
        }
    }
}

/// What became of something that was asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub number: u64,
    /// What landed at once. That can be more than what was asked for, or not that at all, if it has to wait.
    pub landed: Option<Landed>,
    /// If it's waiting.
    pub waiting: Option<Waiting>,
}

/// One line of the list of what's waiting.
#[derive(Clone, Debug, PartialEq)]
pub struct Waiting {
    pub number: u64,
    pub who: Who,
    pub title: String,
    pub tracks: Vec<Id>,
    pub is_cue: bool,
    /// What it will still do, if it's a cue.
    pub acts: Vec<Act>,
    pub asked: When,
    /// When it lands. Nothing if its moment has come and it needs something else first, or if the song is going round
    /// a stretch that never gets there, or if it stops before by itself.
    pub lands: Option<Place>,
    /// Where the song stops by itself before this one's moment comes, as things are now. If the end moves on it lands at its moment
    /// all the same, and then [`lands`](Self::lands) says so again.
    pub ends_first: Option<Ticks>,
    /// Where its ramp ends, by the running clock as [`lands`](Self::lands) is, as things are now. Of several it's the last end.
    /// Nothing if it has no ramp, or if it isn't known when it lands.
    pub ramp_ends: Option<Ticks>,
    /// Its moment has come, and it lands as soon as what it needs is there.
    pub held: bool,
    /// Whether what it needs is known. For one that's held it isn't for a moment, until
    /// [`Stage::work_on_the_list`](crate::Stage::work_on_the_list) has finished, and then the next two are empty.
    pub worked_out: bool,
    /// The changes that have to land first.
    pub needs: Vec<u64>,
    /// The recordings that have to be loaded first.
    pub loading: Vec<Arc<str>>,
    /// What undid it, if it's undone already. It's still in the list, because it can be heard until its undo lands. If that's
    /// undone too, this is empty again.
    pub undone_by: Option<UndoneBy>,
    /// What it makes that's still in the song, without what's inside something it also makes. What an undo brings back counts.
    pub makes: Vec<Id>,
}

/// The change that undid another one, and whose it is. It can be out of the list already.
#[derive(Clone, Debug, PartialEq)]
pub struct UndoneBy {
    pub number: u64,
    pub who: Who,
}

/// Something to tell someone about a change or a cue.
#[derive(Clone, Debug, PartialEq)]
pub struct News {
    pub to: Who,
    pub number: u64,
    pub what: Told,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// Its moment was worked out again, or its bar has another number. `was` and `is` say each place in bars: the old one by the
    /// signatures from before that, which nobody can look up later. One that was held for something has no old place.
    Moved {
        from: Option<Place>,
        to: Option<Place>,
        was: Option<BarBeat>,
        is: Option<BarBeat>,
    },
    /// It landed early, because this change of a person's needed it, or this cue launched a clip that it makes. Both are
    /// told.
    CameForward { because: u64 },
    /// It's still waiting, but this undo brought back the value it sets, or a person set the same. Both are told.
    HeardEarly { because: u64 },
    /// It was undone, and this undo brought it back before its moment, so it waits for that again. Or this undid what a person had
    /// set to the same. Whoever asked for it is told.
    WaitsAgain { because: u64 },
    /// Its moment came, and it has to wait for these changes and recordings.
    Waits {
        needs: Vec<u64>,
        loading: Vec<Arc<str>>,
    },
    /// Someone else took it back before it landed: cancelled it, or undid it and that has landed.
    Cancelled { by: Who },
    /// It would have put another source on a track and taken this effect away. Before that, `sent`, a track, was sent in and goes
    /// through the effect, so it could have been louder all at once. It was given up, and so were these, which needed it.
    GaveWay {
        sent: Id,
        effect: Id,
        with: Vec<u64>,
    },
    /// Everything that agents had waiting or running was ended, and this was theirs. The number is the entry's in the log.
    AgentsStopped { by: Who, yours: Yours },
    /// A person opened a version of the song, so this was taken out. That version has it.
    VersionOpened { by: Who, kept_in: u64 },
    /// It would have started, stopped or moved the song, and a person did that first.
    PersonFirst,
    /// The same, and the song came to its end before that.
    SongEnded,
    /// It was for a bar inside the loop that had gone by, and that doesn't come round any more. So it lands on the next bar line.
    WentBy { bar: i64, to: Option<Place> },
    /// It would have started a loop or turned it off, and someone else did that instead: which bars they chose, or none.
    OtherLoop { by: Who, bars: Option<String> },
    /// It would have launched, stopped or given back this track, and a person did one of those to it for the same moment, or while this still waited for its clip.
    /// On this track it did nothing at all. `does` is what the person did there. `waited`: this was asked for an earlier moment,
    /// and its clip wasn't ready then. `rest`: it did something else, and all of that.
    PersonsTrack {
        track: Id,
        by: Who,
        does: Act,
        waited: bool,
        rest: bool,
    },
    /// It would have launched this clip, but that's not in the song any more.
    ClipIsGone { clip: Id },
    /// It would have started this player, but that or its clip isn't in the song any more.
    PlayerIsGone { player: Id },
    /// This player's first run went wrong, so it wasn't started. The one that was running on the clip goes on, if there was one.
    PlayerDidntStart {
        player: Id,
        why: String,
        goes_on: Option<Id>,
    },
    /// The player it started doesn't run any more. It stopped by itself, or someone else stopped it.
    PlayerEnded { player: Id, how: Ended },
    /// It would have done something to this setting, and someone took hold of it first. The rest of it still happens.
    KnobTaken { node: Id, setting: String, by: Who },
    /// Its ramp didn't begin: the node was swapped while it waited, and the setting has another unit now, can't go there, or is
    /// gone.
    RampDoesntFit { node: Id, setting: String },
    /// Its ramp was on the way there, and someone took hold of the knob when it was here. It's over.
    RampTaken {
        node: Id,
        setting: String,
        by: Who,
        here: f64,
        there: f64,
    },
    /// It would have done something to the tempo, and someone took hold of that first. The rest of it still happens.
    TempoTaken { by: Who },
    /// It was taking the tempo there, and someone took hold of it when it was here. It's over.
    TempoRampTaken { by: Who, here: f64, there: f64 },
}

/// What a cancelled edit or cue left behind.
#[derive(Clone, Debug, PartialEq)]
pub struct Cancelled {
    /// The change that undid it. A cue has none.
    pub undo: Option<u64>,
    /// What landed at once because of it.
    pub landed: Option<Landed>,
}
