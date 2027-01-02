//! `look` runs on the song's own thread, so in a large song a slow one makes what comes next late (#681). This counts how many
//! of the song's records it reads, and no time, so it says the same on a busy computer.
use super::*;
use song::Part;

/// So many reads for each more track, and no more. It takes 48 and 56, nearly all for the names, which are worked out once.
const MOST: u64 = 75;

/// Each track has a box, an effect, clips, and a curve and a player on one of them.
fn song_with(tracks: usize) -> Made {
    let mut made = large(tracks, 2, 1);
    let all: Vec<Id> = made.song().records().of(Kind::Track).map(|t| t.0).collect();
    for track in all.into_iter().filter(|id| *id != Id::MAIN) {
        // Long, so that a hundred tracks don't all fit even with a short line each.
        let name = format!("{track} {}", "long ".repeat(12));
        made.set(track, "name", name.as_str(), "Robin");
        let clip = timeline(made.song().records(), track)[0];
        let filter = made.node(track, "filter", "Filter");
        let level = made.own(track, Part::Level);
        made.joined(filter, level, "sound");
        let fields = [
            ("in", clip.into()),
            ("node", filter.into()),
            ("setting", "cutoff".into()),
        ];
        made.make(Kind::Curve, fields);
        let fields = [
            ("name", format!("Player {track}").into()),
            ("on", clip.into()),
            ("code", "function loop({notes}) { return notes }".into()),
            ("seed", 1i64.into()),
            ("by", "Juniper".into()),
        ];
        made.make(Kind::Player, fields);
    }
    made
}

/// What one look at this reads.
fn reads(tracks: usize, at: &[&str], left_out: &str) -> u64 {
    let made = song_with(tracks);
    let mut seen = Seen::from_now(made.song());
    let before = song::reads();
    let says = read_song(&made, &mut seen, true, at, None).unwrap();
    let reads = song::reads() - before;
    assert!(says.contains(left_out), "{says}");
    reads
}

fn stays_fast(at: &[&str], left_out: &str) {
    let (some, more) = (reads(100, at, left_out), reads(200, at, left_out));
    let each = more.saturating_sub(some) / 100;
    println!("{at:?}: 100 tracks take {some} reads, 200 take {more}, so {each} for each one more");
    assert!(
        each <= MOST,
        "{each} reads for each more track: {some}, then {more}"
    );
}

#[test]
fn a_look_at_a_large_song_does_not_go_through_all_of_it_for_each_track() {
    stays_fast(&[], "tracks left out: ");
}

#[test]
fn a_look_at_many_players_does_not_go_through_the_song_for_each_one() {
    stays_fast(&["players"], "Player ");
}
