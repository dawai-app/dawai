//! The song: its records, the one kind of change, and undo.
//!
//! - [`KINDS`] is the one table of what a song can hold. A new kind or field is one entry there.
//! - [`Records`] is what's in a song, and always valid. The sounding copy is one of these too.
//! - [`Song`] is that and its history: [`Song::edit`], [`Song::undo`], and who changed what.
//! - [`People`] is who has worked on a song, and what they're called.
//! - [`saving`] keeps a song in a folder, with its history, its people and its recordings, and opens it again.
//! - [`folders`] says which folders dawai may use at all, for songs and for its own files.
//! - [`random`] makes edits from the table alone, for tests here and in the crates above.
//!
//! It never names a node. It's told which exist, in [`Nodes`].

mod actions;
mod aside;
mod few;
pub mod folders;
mod history;
mod id;
mod kinds;
mod lookup;
mod nodes;
mod odd;
mod on_top;
mod people;
mod pitch;
mod places;
pub mod random;
mod records;
mod refusal;
mod rules;
pub mod saving;
mod sentence;
mod slices;
mod song;
mod value;
mod words;

pub use actions::{
    AddNode, AddSample, AddSend, AddTrack, Added, Along, Automated, Cleared, ClipAt, CopyBars,
    CopyNode, CopyRack, CopyTrack, CurveOf, Deed, Ends, HearsAll, Held, HoldSwitch, MoveNote,
    MovePoint, MoveRow, MovedBars, NewClip, NewCurve, NewNote, Order, Outcome, PastEnd, Place, Put,
    PutPoints, RackSort, ReplaceNotes, ReplaceStretch, RowAt, SecondStays, SongDraft, StayedBehind,
    StaysBehind, Stretched, Swap, SwapInstrument, Swapped, Switched, Unautomated, Went,
    effect_a_swap_takes, goes_through_in_its_box, heard_sources,
};
pub use few::{Timed, few_points};
pub use history::{TOO_OLD, UNDO_CHANGE};
pub use id::Id;
pub use kinds::{FieldInfo, Hold, If, KINDS, Kind, KindInfo, LONGEST, MODES, Needed, SAMPLE_LISTS};
pub use nodes::{List, NodeInfo, Nodes, Part, Said, Scale, Setting, TrackNodes, Written};
pub use odd::{FeedsBack, Odd, What};
pub use on_top::{Fit, LeftOut, MadeFor, OneEdit, Replaced};
pub use people::{People, Person};
pub use pitch::{NoteNames, read_note_name};
#[cfg(debug_assertions)]
pub use records::reads;
pub use records::{Fact, Record, Records, Step, numbered, plain_name};
pub use refusal::{Cause, IN_THE_SAME_EDIT, Refusal, Round, Why};
pub use rules::is_on;
pub use sentence::{
    FromTo, Words, from_to_lines, name_of_setting, setting_in_a_sentence,
    what_an_undo_changed_but_cables, what_changed,
};
pub use slices::Recording;
pub use song::{By, CancelledAll, Change, Group, Song, Undid, Who};
pub use value::{Field, Value};
