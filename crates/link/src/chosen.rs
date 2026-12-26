//! What the person has chosen in a window, for an agent to know what they mean by "this". It only passes through here: whoever
//! has the song keeps it, and nobody's song or window changes by it.
use serde_json::{Map, Value as Json};
use song::{Id, Kind, LONGEST, Records};
use time::Ticks;

/// The most things that are kept of it.
const MOST: usize = 200;

/// All of one kind: notes, clips, tracks or nodes. They were in the song when it was said.
#[derive(Clone, Debug, PartialEq)]
pub struct Chosen {
    pub ids: Vec<Id>,
    /// From where to before where, if it's these bars of the tracks.
    pub bars: Option<(Ticks, Ticks)>,
    /// There were too many, and the rest is left out.
    pub are_more: bool,
}

impl Chosen {
    /// Nothing if nothing is chosen. What can't be read is left out, because no window waits for an answer to this.
    pub(crate) fn read(said: &Map<String, Json>, song: &Records) -> Option<Chosen> {
        let all = said.get("ids")?.as_array()?;
        let all = all.iter().filter_map(|id| id.as_str()?.parse::<Id>().ok());
        let mut all = all.filter(|id| song.get(*id).is_some()).peekable();
        let kind = all.peek()?.kind();
        if !matches!(kind, Kind::Note | Kind::Clip | Kind::Track | Kind::Node) {
            return None;
        }
        let mut ids: Vec<Id> = all.filter(|id| id.kind() == kind).collect();
        // A song can have more tracks than that, and then "every track" has to stay true.
        let are_more = kind != Kind::Track && ids.len() > MOST;
        if are_more {
            ids.truncate(MOST);
        }
        let time = |field| {
            let at = Ticks::from_quarters(said.get(field)?.as_f64()?);
            (0..=LONGEST).contains(&at.0).then_some(at)
        };
        let bars = time("from").zip(time("to"));
        let bars = bars.filter(|(from, to)| kind == Kind::Track && from < to);
        Some(Chosen {
            ids,
            bars,
            are_more,
        })
    }
}
