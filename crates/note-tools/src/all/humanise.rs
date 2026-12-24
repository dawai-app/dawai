use crate::{Hold, Setting, Tool};
use time::Ticks;

pub fn tool() -> Tool {
    let percent = |id, name, help| Setting {
        id,
        name,
        help,
        holds: Hold::Whole { low: 0, high: 100 },
        start: 0i64.into(),
        unit: "%",
        is_the_grid: false,
    };
    Tool {
        id: "humanise",
        name: "Humanise",
        help: "Loosens a stiff part (humanize): moves notes a little off the beat and changes how loud they are, by chance.",
        changes_pitch: false,
        amount: Some("timing"),
        example: Some(30i64.into()),
        settings: vec![
            percent(
                "timing",
                "Timing",
                "How far notes can move. 100 % is up to 1/16 of a beat, either way.",
            ),
            percent(
                "velocity",
                "Velocity",
                "How far velocities can change. 100 % is up to 40, either way.",
            ),
            Setting {
                id: "seed",
                name: "Seed",
                help: "Another number is another try. The same one gives the same.",
                holds: Hold::Whole {
                    low: 0,
                    high: 999_999,
                },
                start: 1i64.into(),
                unit: "",
                is_the_grid: false,
            },
        ],
        change: |given, notes| {
            let seed = given.whole("seed");
            let [timing, velocity] = ["timing", "velocity"].map(|id| given.whole(id));
            for note in notes {
                // From the seed and the note's own place alone, so other notes make no difference.
                let one = mix(mix(mix(seed as u64) ^ note.at.0 as u64) ^ note.pitch as u64);
                note.at = Ticks(note.at.0 + share(chance(one), 60 * timing));
                note.vel += share(chance(mix(one)), 40 * velocity);
            }
        },
    }
}

/// splitmix64.
fn mix(x: u64) -> u64 {
    let x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// From -1000 to 1000.
fn chance(x: u64) -> i64 {
    (x % 2001) as i64 - 1000
}

/// `chance` thousandths of `most` hundredths, to the nearest whole.
fn share(chance: i64, most: i64) -> i64 {
    let x = chance * most;
    (x + x.signum() * 50_000) / 100_000
}
