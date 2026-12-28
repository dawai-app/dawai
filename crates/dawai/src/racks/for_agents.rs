//! The saved racks for agents: the list that `find` and `edit` look in, a new one, and one on its way into the song. It comes the way it
//! does for a window, as [`Comes`].
use super::*;
use crate::from_window::CameIn;
use link::{BringsRack, NotTaken};
use tools::{CantUse, RackHere, RackSaved, Refusal, SavedOne, SavedRacks};

impl Racks {
    /// As they are now, or that they haven't been read. It doesn't wait for the disk.
    pub(crate) fn for_agents(&self) -> SavedRacks {
        match self.list() {
            None => SavedRacks::Reading,
            Some(Err(why)) => SavedRacks::Cant(why),
            Some(Ok(all)) => SavedRacks::Read(all.into_iter().map(for_an_agent).collect()),
        }
    }
}

impl Racks {
    /// Waits for the disk. It's always a new one, beside those that are there.
    pub(crate) fn saves_for_an_agent(&self, to_save: RackToSave) -> Result<RackSaved, Refusal> {
        let saved = self.save_or_say(to_save)?;
        Ok(RackSaved {
            name: saved.name,
            was_taken: saved.beside.is_some(),
            without: saved.without,
        })
    }
}

fn for_an_agent(one: Saved) -> SavedOne {
    SavedOne {
        number: one.number,
        name: one.name,
        rack: one.rack.map_err(|wrong| match wrong {
            Wrong::Newer(_) => CantUse::Newer,
            Wrong::Damaged(_) => CantUse::Damaged,
        }),
    }
}

impl Comes {
    /// Waits for the disk, and for how loud it is. If nobody uses what it gives, that goes from the song's folder again.
    pub(crate) fn for_an_agent(
        mut self,
        is_wanted: &dyn Fn() -> bool,
    ) -> Result<RackHere, Refusal> {
        self.brings(is_wanted).map_err(says)?;
        let came = self.came.clone();
        drop(self);
        // Nobody else has it, as no window waits for this one.
        let came = Arc::into_inner(came).and_then(|came| came.one.into_inner());
        let Some(CameIn::Rack(one, new)) = came else {
            return Err(Refusal::new("There was a fault in dawai", "Try again"));
        };
        Ok(RackHere {
            rack: one.rack,
            new,
            lower: one.instead.and_then(|its| its.lower),
        })
    }
}

/// A person is told the same.
pub(crate) fn says(no: NotTaken) -> Refusal {
    Refusal::new(no.wrong, no.fix)
}
