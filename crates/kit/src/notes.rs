//! The Notes box: it holds nodes, and runs them once for each note. Only its description is here. The engine does its
//! work, and finds it by `holds_nodes`, never by name.
use crate::*;

choices!(Play: Poly, Mono, Legato);
choices!(Until: LetGo = "Let go", TheEnd = "The end");

node! {
    id: "notes", name: "Notes box",
    about: "Holds nodes, and runs them once for each note.",
    takes: [notes],
    gives: Sound,
    runs: Once,
    holds_nodes: true,
    settings: {
        voices:   Count(1.0..64.0)     = 16.0,        "How many notes can sound at once.";
        play:     Choice(Play)         = Play::Poly,  "Poly plays chords. Mono plays one note at a time. Legato does too, and slides on without starting again if a note begins before the last one ends. Notes that only touch start again.";
        glide:    Ms(0.1..5000.0)      = 0.1,         "How long the pitch takes to slide from the last note, also called portamento. 0.1 ms means none.";
        lowest:   Pitch(0.0..127.0)    = 0.0,         "The lowest note it plays.";
        highest:  Pitch(0.0..127.0)    = 127.0,       "The highest note it plays.";
        until:    Choice(Until)        = Until::LetGo, "Whether a note plays until it's let go, or to the end of its sound, as drums do.";
        velocity: Percent(0.0..100.0)  = 100.0,       "How much softer a softly played note is. One played as hard as can be is always at full loudness.";
        attack:   Ms(0.1..10000.0)     = 1.0,         "How long each note takes to rise.";
        decay:    Ms(1.0..20000.0)     = 300.0,       "How long it then takes to fall to the sustain.";
        sustain:  Percent(0.0..100.0)  = 100.0,       "How loud it stays until it's let go.";
        release:  Ms(1.0..20000.0)     = 20.0,        "How long it takes to fade once it's let go.";
    }
    list rows: "Names for its notes, such as the drums of a kit." {
        name:  Text              = "",   "What it's called.";
        note:  Pitch(0.0..127.0) = 36.0, "The note that plays it.";
        choke as "Choke group": Count(0.0..16.0) = 0.0, "A new note ends the others with the same number here, in every Notes box on the track. 0 means no group.";
    }
}

/// Nothing: the engine keeps the voices.
pub struct State<const V: usize>;

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(_: SampleRate) -> Self {
        State
    }

    fn run(&mut self, _: &Settings<V>, _: &mut Io<V>) {}
}
