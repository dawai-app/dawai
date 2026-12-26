//! Volume: how loud dawai is on the person's own Mac. It's in no song, and no tool has a way to move it. An agent can only
//! read it, so that it doesn't turn the song up for someone whose Volume is down.
use crate::Refusal;

/// How it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volume {
    /// In dB from the song's own level, which is 0 and the most there is. `None` is off.
    pub db: Option<f32>,
    /// dawai was started with `--muted`.
    pub is_muted: bool,
    /// dawai has no sound here at all.
    pub has_no_sound: bool,
}

impl Volume {
    /// Its line in the outline of `look`.
    pub(crate) fn line(self) -> String {
        let is = match self.db {
            _ if self.is_muted => {
                return "Volume on this Mac: muted, because dawai was started that way. The person hears nothing here until they start it again without --muted.".into();
            }
            _ if self.has_no_sound => {
                return "Volume on this Mac: none, because dawai has no sound here. The person hears nothing.".into();
            }
            None => "off, so the person hears nothing".into(),
            Some(db) if db >= 0.0 => "Full, as loud as the song is".into(),
            // As the window has it, where only Full is 0.
            Some(db) => format!("{:.0} dB", db.round().min(-1.0)),
        };
        format!(
            "Volume on this Mac: {is}. It's only what the person hears here. You can't change it."
        )
    }
}

/// Whether an agent means this by a name that nothing in the song has.
pub(crate) fn is_meant(name: &str) -> bool {
    name.trim().eq_ignore_ascii_case("volume")
}

/// For an agent that tries to set it.
pub(crate) fn cant() -> Refusal {
    Refusal::new(
        "Volume is how loud dawai is on the person's Mac. It isn't in the song, and only they can move it",
        "How loud something is in the song is its level, such as bass.level. If the person hears too little, ask them to turn Volume up a little at a time, at the bottom left of dawai's window",
    )
}

#[cfg(test)]
mod tests {
    use super::Volume;

    #[test]
    fn its_line_says_how_it_is_and_whose_it_is() {
        let usual = Volume {
            db: Some(-24.0),
            is_muted: false,
            has_no_sound: false,
        };
        let says = |now: Volume| {
            let line = now.line();
            line.strip_prefix("Volume on this Mac: ")
                .unwrap()
                .to_string()
        };
        let whose = "It's only what the person hears here. You can't change it.";
        for (db, is) in [
            (Some(-24.0), "-24 dB"),
            (Some(-6.4), "-6 dB"),
            (Some(-0.1), "-1 dB"),
            (Some(0.0), "Full, as loud as the song is"),
            (None, "off, so the person hears nothing"),
        ] {
            assert_eq!(says(Volume { db, ..usual }), format!("{is}. {whose}"));
        }
        // With neither can anything be heard, whatever it's at. Muted comes first, as in the window.
        let none = Volume {
            has_no_sound: true,
            ..usual
        };
        assert!(says(none).starts_with("none, because dawai has no sound here."));
        for muted in [none, usual] {
            let muted = Volume {
                is_muted: true,
                ..muted
            };
            assert!(says(muted).starts_with("muted, because"));
        }
    }
}
