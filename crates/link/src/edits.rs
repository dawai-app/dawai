//! An edit that a window asks for, put together in a draft of the song: plain steps and larger actions in turn, each on the
//! song as the ones before left it. What comes out are plain steps for one change.
use crate::actions::{self, Doing, HowItFits, No};
use crate::files::Brought;
use crate::sounds;
use crate::steps::{self, MadeUp, Wrong};
use serde_json::Value as Json;
use song::saving::Sound;
use song::{Id, Outcome, Refusal, Song, SongDraft, Step, Who};
use stage::levels::ToFit;

pub struct Edit {
    pub steps: Vec<Step>,
    /// Which of the window's steps each of those is from.
    of: Vec<usize>,
    pub new: MadeUp,
    /// Nothing if the song won't take it. Then whoever hands it the steps is told why.
    pub told: Option<Told>,
    /// It uses what the window brought.
    pub uses_file: bool,
    /// What there is to measure before it's done, if that was asked.
    pub to_fit: Option<ToFit>,
}

/// What an edit does, beside its facts.
#[derive(Default)]
pub struct Told {
    pub outcome: Outcome,
    /// Each node and setting with a curve that has no place on the track of a clip that was given in full.
    pub no_place: Vec<(Id, String)>,
    /// Each node and setting that was recorded, where what was there before came back after it.
    pub came_back: Vec<(Id, String)>,
    /// Each Notes box or rack that was turned down as it came to another track, and by how many dB.
    pub turned_down: Vec<(Id, f64)>,
}

pub enum Not {
    Wrong(Wrong),
    /// The song refused this one of the window's steps, or without one, to start the group again.
    Refused {
        refusal: Refusal,
        step: Option<usize>,
        new: MadeUp,
    },
    /// This one of the window's steps isn't to be done, though the song would take it.
    Here {
        not: sounds::Not,
        step: usize,
        new: MadeUp,
    },
}

impl From<Wrong> for Not {
    fn from(wrong: Wrong) -> Not {
        Not::Wrong(wrong)
    }
}

impl Edit {
    /// Which of the window's steps this refusal is about, if that's known.
    pub fn step_behind(&self, refusal: &Refusal) -> Option<usize> {
        let about = |step: &Step| match step {
            Step::Make { id, .. } | Step::Set { id, .. } => *id,
            Step::Remove(id) => *id,
        };
        let mut each = self.steps.iter().zip(&self.of);
        let step = each.find(|(step, _)| Some(about(step)) == refusal.id);
        step.map(|(_, n)| *n)
    }
}

/// The group an edit goes in.
#[derive(Clone, Copy, Default)]
pub struct InGroup<'a> {
    /// Its first change, if there is one already.
    pub first: Option<u64>,
    /// Whose group is started again with this edit, and its name. See [`Song::edit_again`].
    pub again: Option<(&'a Who, &'a str)>,
}

fn begin<'a>(song: &'a mut Song, group: InGroup) -> Result<SongDraft<'a>, Refusal> {
    match group.again {
        Some((who, name)) => song.draft_again(who, name),
        None => Ok(song.draft()),
    }
}

/// `brought`: the file or the saved rack that this window has just brought. `fits`: see [`HowItFits`]. `ready`: the sounds that
/// have files.
pub fn put_together(
    song: &mut Song,
    steps: Vec<Json>,
    group: InGroup,
    brought: Option<Brought>,
    fits: HowItFits,
    ready: &[Sound],
) -> Result<Edit, Not> {
    let new = steps::new_names(&steps)?.into_iter();
    let new: MadeUp = new.map(|(name, kind)| (name, song.new_id(kind))).collect();
    if steps.iter().any(|step| step.get("do").is_some()) {
        return with_actions(song, steps, new, group, brought, fits, ready);
    }
    let steps = steps.into_iter().map(|step| steps::read_step(step, &new));
    let steps = steps.collect::<Result<Vec<_>, _>>()?;
    let mut draft = match begin(song, group) {
        Ok(draft) => draft,
        Err(refusal) => {
            let step = None;
            return Err(Not::Refused { refusal, step, new });
        }
    };
    // A draft refuses in other words, and doesn't know who changed something. So the song itself gets to refuse it.
    let goes = steps.iter().all(|step| draft.step(step.clone()).is_ok());
    let told = goes.then(|| Told {
        outcome: draft.done().1,
        ..Told::default()
    });
    Ok(Edit {
        of: (0..steps.len()).collect(),
        steps,
        new,
        told,
        uses_file: false,
        to_fit: None,
    })
}

fn with_actions(
    song: &mut Song,
    steps: Vec<Json>,
    mut new: MadeUp,
    group: InGroup,
    brought: Option<Brought>,
    fits: HowItFits,
    ready: &[Sound],
) -> Result<Edit, Not> {
    let (mut of, mut refused, mut not_here) = (vec![], None, None);
    // The song is lent to `doing` for as long as that's there.
    let (draft, no_place, came_back, turned_down, uses_file, fits) = {
        let draft = match begin(song, group) {
            Ok(draft) => draft,
            Err(refusal) => {
                let step = None;
                return Err(Not::Refused { refusal, step, new });
            }
        };
        let mut doing = Doing {
            draft,
            no_place: vec![],
            came_back: vec![],
            turned_down: vec![],
            group: group.first,
            shaped: 0,
            brought,
            uses_file: false,
            fits,
            ready,
        };
        for (n, step) in steps.into_iter().enumerate() {
            match one(step, &mut new, &mut doing) {
                Ok(()) => of.resize(doing.draft.steps().len(), n),
                Err(No::Wrong(wrong)) => return Err(wrong.into()),
                Err(No::Song(refusal)) => {
                    refused = Some((n, refusal));
                    break;
                }
                Err(No::Here(not)) => {
                    not_here = Some((n, not));
                    break;
                }
            }
        }
        (
            doing.draft,
            doing.no_place,
            doing.came_back,
            doing.turned_down,
            doing.uses_file,
            doing.fits,
        )
    };
    if let Some((step, not)) = not_here {
        drop(draft);
        return Err(Not::Here { not, step, new });
    }
    if let Some((step, mut refusal)) = refused {
        drop(draft);
        // In a draft nothing has a name yet. What's new only has the one that the window made up.
        let records = song.records();
        let named = |id| records.full_name(id, refusal.field.as_deref());
        refusal.name = refusal.id.and_then(named);
        let step = Some(step);
        return Err(Not::Refused { refusal, step, new });
    }
    let (steps, outcome) = draft.done();
    let told = Some(Told {
        outcome,
        no_place,
        came_back,
        turned_down,
    });
    Ok(Edit {
        steps,
        of,
        new,
        told,
        uses_file,
        to_fit: match fits {
            HowItFits::Asks(to_fit) => to_fit,
            HowItFits::Measured(..) | HowItFits::Reckoned => None,
        },
    })
}

fn one(step: Json, new: &mut MadeUp, doing: &mut Doing) -> Result<(), No> {
    match step {
        Json::Object(step) if step.contains_key("do") => actions::act(step, new, doing),
        step => Ok(doing.draft.step(steps::read_step(step, new)?)?),
    }
}
