//! Lets agents in, and does for the tools what they need of the song.
use crate::folder::Folder;
use crate::{OpenSong, Owner};
use song::{Id, Kind, Step, Who};
use stage::{Ask, Asked, Refused, Stage};
use std::io;
use std::net::TcpListener;
use tools::{Agents, Door, Key, Playback, Seen, Someone};

/// The key in the address. It stays the same, so that an agent's app has to be told only once.
pub const KEY: &str = "agents-key";
/// Every agent that ever connected, by its id and names.
pub const AGENTS: &str = "agents.json";

/// Starts letting agents in. Gives what had to be put right first, to tell whoever started dawai. An error is the reason
/// why there are no agents now.
pub fn open(folder: &Folder, listener: TcpListener, owner: Owner) -> Result<Vec<String>, String> {
    let couldnt = |what: &str, e: io::Error| format!("it couldn't {what}: {e}");
    let mut said = vec![];

    let kept = folder.keeps(KEY);
    let saved = kept
        .read()
        .map_err(|e| couldnt("read the key for agents", e))?;
    let is_there = saved.is_some();
    let text = saved.and_then(|saved| String::from_utf8(saved).ok());
    let key = match text.as_deref().and_then(Key::saved) {
        Some(key) => key,
        None => {
            if is_there {
                said.push(
                    "the key for agents was damaged, so there's a new one. Connect them again."
                        .into(),
                );
            }
            let key = Key::new().map_err(|e| couldnt("make a key for agents", e))?;
            let written = kept.write(&format!("{}\n", key.secret()));
            written.map_err(|e| couldnt("save the key for agents", e))?;
            key
        }
    };

    let kept = folder.keeps(AGENTS);
    let read = kept
        .read()
        .map_err(|e| couldnt("read which agents there are", e))?;
    // It's looked at before it's handed over, because `kept` goes with it.
    let right = read.map(|read| {
        let text = String::from_utf8(read).map_err(|_| "it isn't text")?;
        Agents::new(Some(&text), |_| Ok(()))?;
        Ok(text)
    });
    let read = match right.transpose() {
        Ok(read) => read,
        // Their ids are in the songs they worked on too, so there they come back as who they were.
        Err(why) => {
            let why: String = why;
            kept.set_aside()
                .map_err(|e| couldnt("set the damaged list of agents aside", e))?;
            said.push(format!(
                "the list of agents was damaged ({why}), so it's now {AGENTS}.damaged."
            ));
            None
        }
    };
    let agents = Agents::new(read.as_deref(), move |text| kept.write(text))?;

    let ask = move |job: tools::Job| owner.ask(move |song| job(song));
    let door = Door {
        key,
        agents,
        ask: Box::new(ask),
    };
    tools::open(listener, door).map_err(|e| couldnt("let agents in", e))?;
    Ok(said)
}

impl tools::Dawai for OpenSong {
    fn stage(&self) -> &Stage {
        self.stage()
    }

    fn playback(&self) -> Playback {
        let now = self.sounding();
        Playback {
            is_playing: now.is_playing,
            at: now.at,
        }
    }

    /// Until people are kept with the song (#60), there's one: whoever is at this Mac. An agent reads this name, so it
    /// can't be "You", as in the window.
    fn people(&self) -> Vec<Someone> {
        vec![Someone {
            who: Who::new("p1"),
            name: "the person".into(),
            before: vec![],
            is_person: true,
        }]
    }

    /// Nobody has to know yet. The window does, once it's connected (#303).
    fn joins(&mut self, _: &Who, _: &str) {}

    fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        self.undo(number, ask)
    }

    fn new_id(&mut self, kind: Kind) -> Id {
        self.make_steps(|song| song.new_id(kind))
    }

    fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        self.edit(steps, ask)
    }

    /// Once songs are opened (#326), an agent the song knows starts from the number that's kept with it.
    fn take_seen(&mut self, who: &Who) -> Option<Seen> {
        self.seen.remove(who)
    }

    fn keep_seen(&mut self, who: &Who, seen: Seen) {
        self.seen.insert(who.clone(), seen);
    }
}
