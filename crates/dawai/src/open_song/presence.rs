//! What each agent is doing, as far as dawai can know: it only hears of calls, and never whether an agent is still there. So
//! it's never said that one is connected, or gone.
use super::OpenSong;
use link::Is;
use song::Who;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tools::HERE;

/// This long after its last call the windows still show an agent.
const SHOWN: Duration = Duration::from_secs(60 * 60);

/// Those that have called since dawai started.
pub(super) type Called = HashMap<Who, Calls>;

#[derive(Debug)]
pub(super) struct Calls {
    /// When the last one began or ended.
    last: Instant,
    /// How many run now.
    running: usize,
    /// As it was when this was last looked at.
    is: Option<Is>,
    /// There's a new key since, and it hasn't called with that yet.
    has_old_key: bool,
}

impl Calls {
    /// `has_going`: whether something of its waits or runs. It's only asked if that matters, because it takes a while.
    fn now(&self, now: Instant, has_going: impl FnOnce() -> bool) -> Option<Is> {
        let ago = now.saturating_duration_since(self.last);
        if self.running > 0 {
            Some(Is::Working)
        } else if ago <= HERE || has_going() {
            Some(Is::Here)
        } else {
            (ago <= SHOWN).then_some(Is::Quiet)
        }
    }
}

impl OpenSong {
    /// An agent's call has begun, so it's here and not only from an earlier time.
    pub fn called(&mut self, who: &Who, now: Instant) {
        let calls = self.called.entry(who.clone()).or_insert(Calls {
            last: now,
            running: 0,
            is: None,
            has_old_key: false,
        });
        calls.last = now;
        calls.running += 1;
        let is_back = std::mem::take(&mut calls.has_old_key);
        if !self.looks_who_is_here(now) && is_back {
            self.tells_who_there_is();
        }
    }

    /// There's a new key for agents, and none of them can have it yet.
    pub(super) fn nobody_knows_the_key(&mut self) {
        for calls in self.called.values_mut() {
            calls.has_old_key = true;
        }
        self.tells_who_there_is();
    }

    pub(super) fn has_old_key(&self, who: &Who) -> bool {
        self.called.get(who).is_some_and(|calls| calls.has_old_key)
    }

    /// One of them has ended, however that went.
    pub fn call_ended(&mut self, who: &Who, now: Instant) {
        if let Some(calls) = self.called.get_mut(who) {
            calls.last = now;
            calls.running = calls.running.saturating_sub(1);
        }
        self.looks_who_is_here(now);
    }

    /// Time passes with nobody asking for anything, and what waits or runs ends by itself. Says whether that changed what the
    /// windows show.
    pub fn looks_who_is_here(&mut self, now: Instant) -> bool {
        let mut has_changed = false;
        for (who, calls) in &mut self.called {
            let is = calls.now(now, || tools::has_something_going(&self.stage, who));
            has_changed |= std::mem::replace(&mut calls.is, is) != is;
        }
        if has_changed {
            self.tells_who_there_is();
        }
        has_changed
    }

    /// As it was when that was last looked at. Nothing for one that hasn't called.
    pub(super) fn what_it_is(&self, who: &Who) -> Option<Is> {
        self.called.get(who)?.is
    }
}

#[cfg(test)]
mod tests;
