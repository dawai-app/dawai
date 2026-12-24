//! What `cue` does to tracks: `launch`, `stop` and `back`. How they're read, and what a reply says beside when it lands.
use super::TAKES;
use crate::about::{in_order, listed, quoted_name, shown_name};
use crate::names::Names;
use crate::performed::{is_playing, loading, recording, together};
use crate::undo::whose;
use crate::{Call, Refusal};
use song::{Id, Kind, Records};
use stage::{Act, Asked, OnTrack, TrackPlays, Waiting};
use std::collections::BTreeSet;
