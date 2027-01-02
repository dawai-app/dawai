//! Who is here, when changes land, private tries, performing, running players and hearing.
//! It never sees the engine: it asks the translator.
//!
//! So far it's when changes land, what each track plays, and which settings something else sets than the song. [`Stage`] has the song, which has every edit at once, and
//! the sounding copy, which gets each one at its musical moment. "When changes land" in plan/core.md has the rules.
//!
//! - `clock` is the running clock: how much has been played, and where in the song that is.
//! - `moments` works out when something lands, and works it out again when the song's course changes.
//! - `looping` is the bars that go round while people and agents work on them, and `loops_in_line` is asking for that.
//! - `moved_bars` is what becomes of the loop and of the song's place when bars are put in or taken out.
//! - `landing` is what may land, and what that does to the sounding copy. It knows nothing of time.
//! - `about` says which tracks and clips an edit is about, and whether it can be heard before its moment.
//! - `shape` uses a note tool in an edit.
//! - `unheard` says which waiting lines nothing will be heard of.
//! - `performing` is what's performed beside the song, and `taken` the part of it that's about settings.
//! - `playing_now` is all of that at one moment, for whoever measures the next bars where nobody hears them.
//! - `tempo` is a tempo that a hand or a ramp has moved, and how it goes back to the song's.
//! - `recording` is what a person sets knobs to while the song plays, on its way into a line.
//! - `players` is which players run, what they're to be run for, and what comes of it.
//! - `find` is the one search, for agents and the window.
//! - `levels` is how loud a source begins, also in place of another.
//! - `moving` puts a node somewhere else, also on another track, for agents and the window.
//! - `ends` says whether the song has played to its end, and what could still begin.
//! - `ahead` is what's to come up to there: the next bars, and what waits that the song stops before.
//! - `log` is what happened, by number, with how it was before, so that any of the last ten minutes can be found again.
//! - `gives_way` is what becomes of an agent's waiting swap when another track is sent through what it would take away.
//! - `stop_agents` ends everything that agents have waiting or running.
//! - `keep` makes clips of the last bars that were heard, from the log.
//! - `played` says which bars were played since a change landed, from the log.
//! - `asking`, `settle` and `stage` join those up, with the one queue.

mod about;
mod ahead;
mod asking;
mod clock;
mod ends;
mod find;
mod gives_way;
mod keep;
mod landing;
pub mod levels;
mod log;
mod looping;
mod loops_in_line;
mod marker;
mod moments;
mod moved_bars;
mod moving;
mod opening;
mod performing;
mod played;
mod players;
mod playing_now;
mod recording;
mod rests;
mod said;
mod settle;
mod shape;
mod stage;
mod stop_agents;
mod taken;
mod tempo;
mod turned_on;
mod when;

pub use ::players::{
    Ask as ToRun, Gave, Moves as PlayerMoves, Note as PlayersNote, Setting as PlayersValue,
    Stopped, To, in_words as changed_in_words,
};
pub use ahead::NextBar;
pub use clock::{Place, time_map, try_time_map};
pub use find::{AboutTool, Found, Is, Item, Things, meant};
pub use keep::{
    CantKeep, First, GoesRound, ItsPlayer, Keep, KeepPress, MOST_WRITTEN, NotKept, Replaced, Stays,
    ToKeep, Top, WhichBars,
};
pub use log::{
    Did, Entry, LoopPlayed, Moves, Noted, Press, Ran, SetBy, Then, Together, WasSet, What,
};
pub use looping::{Looping, Loops, bars_in_words};
pub use loops_in_line::MORE_BARS;
pub use moving::{
    CameAcross, Used, add_saved, copy_rack, in_a_rack, move_node, move_rack, put_rack, use_rack,
};
pub use note_tools::{
    Refusal as ToolRefusal, Setting as ToolSetting, Tool as NoteTool, Which, tools as note_tools,
};
pub use opening::{Opening, Opens};
pub use performing::{OnTrack, TrackPlays};
pub use played::{PlayedSince, Since};
pub use players::{
    Ended, Finds, FirstLoops, InLoop, LeftOut, LoopPlays, NoNotes, PlayerIs, PlayersSetting,
    Points, PutRight, SetsTried, TrackGiven, is_too_short, sets_tried,
};
pub use playing_now::{PlayingNow, RUN_IN};
pub use recording::{ComesBack, LetGo, Recorded, Recording, RecordingOver, Writing};
pub use said::{
    Act, Ask, Asked, Cancelled, Landed, Long, News, Restart, Told, Turn, UndoneBy, Waiting,
};
pub use shape::{MOST_SHAPED, NotShaped, Shaped, shape};
pub use stage::Stage;
pub use stop_agents::{StoppedAgents, Yours};
pub use taken::{InAFile, Line, Mover, Moving, Next, SettingTaken, Taker, Waits};
pub use tempo::{TEMPOS, TempoBy, TempoTaken};
pub use translator::{
    About, AboutSetting, Added, IsSet, MACRO, Performed, Sort, Then as PointThen,
};
pub use turned_on::{EndedByIt, TurnedOn};
pub use when::{Refused, When};
