//! Replies that would be too long: what they leave out, how the rest is asked for, and that it never goes on for ever.
use super::*;
use crate::about::in_order;

/// The calls a cut reply gives, as the names and the bars in them.
fn calls(reply: &str) -> Vec<(Vec<String>, Option<String>)> {
    let Some((_, rest)) = reply.split_once("\nCut here, ") else {
        return vec![];
    };
    let calls = rest.match_indices("look {").map(|(n, _)| {
        let call = &rest[n + 5..];
        let mut values = serde_json::Deserializer::from_str(call).into_iter::<serde_json::Value>();
        let call = values.next().unwrap().unwrap();
        let names = call["at"].as_array().unwrap().iter();
        let names = names.map(|name| name.as_str().unwrap().to_string());
        (names.collect(), call["bars"].as_str().map(str::to_string))
    });
    calls.collect()
}

#[test]
fn a_cut_reply_says_how_to_read_the_rest() {
    let made = large(1, 4, 400);
    let mut seen = Seen::from_now(made.song());
    let mut found: BTreeSet<String> = BTreeSet::new();
    let mut next = vec![(vec!["Track 0".to_string()], None::<String>)];
    let mut replies = 0;
    while let Some((names, bars)) = next.pop() {
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let reply = read_song(&made, &mut seen, false, &names, bars.as_deref()).unwrap();
        let mut clip = String::new();
        let (text, _) = reply.split_once("\nCut here, ").unwrap_or((&reply, ""));
        for line in text.lines() {
            if let Some((name, _)) = line.split_once(", a clip on ") {
                clip = name.to_string();
            } else if line.contains('|') && line.ends_with(" v96") {
                found.insert(format!("{clip} {line}"));
            }
        }
        next.extend(calls(&reply));
        replies += 1;
        assert!(replies < 30, "it goes on for ever");
    }
    assert_eq!(found.len(), 4 * 400);
}

/// Follows every call that replies give, and says what they all said. No call is given twice.
fn follow(made: &Made, seen: &mut Seen, names: &[&str], bars: Option<&str>) -> Vec<String> {
    let names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
    let mut next = vec![(names, bars.map(str::to_string))];
    let mut asked = vec![];
    let mut replies = vec![];
    while let Some(call) = next.pop() {
        assert!(!asked.contains(&call), "{call:?} is asked for again");
        let names: Vec<&str> = call.0.iter().map(String::as_str).collect();
        let reply = read_song(made, seen, false, &names, call.1.as_deref()).unwrap();
        next.extend(calls(&reply));
        asked.push(call);
        replies.push(reply);
    }
    replies
}

#[test]
fn a_bar_with_more_notes_than_fit() {
    let mut made = large(1, 2, 0);
    let clips: Vec<Id> = made.song().records().of(Kind::Clip).map(|c| c.0).collect();
    // The second bar has more than fit in a reply, and the bars after it have some too.
    let at = (0..700).map(|n| 4.0 + f64::from(n) / 240.0);
    let steps = at.chain([0.0, 8.0, 12.0]).map(|at| {
        let id = made.stage.make_steps(|song| song.new_id(Kind::Note));
        let fields = [
            ("in", clips[0].into()),
            ("at", quarters(at)),
            ("pitch", 36i64.into()),
            ("len", quarters(0.25)),
            ("vel", 96i64.into()),
        ];
        Step::make(id, fields)
    });
    let steps = steps.collect();
    made.edit(steps, "Robin");
    let mut seen = Seen::from_now(made.song());
    let all = follow(
        &made,
        &mut seen,
        &["track 0/part 0", "track 0/part 1"],
        None,
    );
    let last = all.iter().find(|reply| reply.contains("can't show yet"));
    let last = last.expect("it says what can't be shown");
    let shown = last.lines().filter(|line| line.starts_with("2|")).count();
    let says = format!(
        "{} more notes of Track 0/Part 0 in bar 2, which look can't show yet",
        700 - shown
    );
    assert!(shown > 200 && last.contains(&says), "{last}");
    let all = all.concat();
    assert!(
        all.contains("\n3|1 C2") && all.contains("\n4|1 C2"),
        "{all}"
    );
    assert!(all.contains("Track 0/Part 1 ("), "{all}");
}

#[test]
fn a_track_whose_first_part_is_too_long() {
    let mut made = Made::new();
    let long = "x".repeat(190);
    let track = made.track(&format!("Bass {long}"), 1.0);
    for n in 0..100 {
        let holder = made.node(track, "notes", &format!("Box {n} {long}"));
        let saw = made.node(holder, "saw", "Saw");
        made.joined(saw, holder, "out");
    }
    let mut seen = Seen::kept(0, 0);
    let name = track.to_string();
    let first = read_song(&made, &mut seen, false, &[&name], None).unwrap();
    assert!(first.contains("\n  In Box "), "{first}");
    let says = format!(
        "the rest of Bass {long}, which look can't show yet; and 200 more things, with look"
    );
    assert!(first.contains(&says), "{first}");
    assert!(
        seen.unseen(made.song(), &who("me"), track, "name")
            .is_some()
    );
    follow(&made, &mut seen, &[&name], None);
}

#[test]
fn the_rest_is_asked_for_with_the_same_bars() {
    let made = large(1, 3, 1_000);
    let mut seen = Seen::from_now(made.song());
    let names = ["track 0/part 0", "track 0/part 1", "track 0/part 2"];
    let reply = read_song(&made, &mut seen, false, &names, Some("1-7")).unwrap();
    let calls = calls(&reply);
    let rest = vec!["Track 0/Part 1".to_string(), "Track 0/Part 2".into()];
    assert_eq!(calls[1], (rest, Some("1-7".into())), "{reply}");
    // A track's bars are the song's, and its clips count their own.
    let reply = read_song(&made, &mut seen, false, &["track 0"], Some("1-24")).unwrap();
    assert!(!reply.contains("1-24"), "{reply}");
    // So with both in one call, each goes on with its own.
    let names = ["track 0", "track 0/part 2"];
    let reply = read_song(&made, &mut seen, false, &names, Some("1-12")).unwrap();
    let calls = self::calls(&reply);
    let with = |bars: Option<&str>| {
        let call = calls.iter().rfind(|(_, b)| b.as_deref() == bars);
        call.map(|(names, _)| names.join(", ")).unwrap_or_default()
    };
    assert_eq!(with(Some("1-12")), "Track 0/Part 2", "{reply}");
    assert_eq!(with(None), "Track 0/Part 1", "{reply}");
}

#[test]
fn an_outline_with_very_much_around_the_tracks() {
    let mut made = Made::new();
    let filters: Vec<Id> = (0..20)
        .map(|n| {
            let track = made.track(&format!("Track {n}"), f64::from(n));
            made.bass(track)[2]
        })
        .collect();
    for n in 0..20 {
        let knob = made.node(Id::SONG, "macro", &format!("Macro {n}"));
        for filter in &filters {
            made.moved(knob, *filter, "cutoff", 12.0);
        }
    }
    for n in 0..30 {
        let name = format!("{n} {}", "y".repeat(190));
        made.make(
            Kind::Section,
            [("name", name.into()), ("at", quarters(f64::from(n)))],
        );
    }
    let mut seen = Seen::kept(0, 0);
    for _ in 0..3 {
        let outline = read_song(&made, &mut seen, false, &[], None).unwrap();
        assert!(outline.contains("\nMacros: Macro 0 ("), "{outline}");
        assert!(
            outline.contains("more: look {\"at\": [\"macros\"]}"),
            "{outline}"
        );
        assert!(outline.contains("\nTrack 0 ("), "{outline}");
    }
}

#[test]
fn a_change_with_a_very_long_title_is_told() {
    let mut desk = desk();
    let filter = desk.song.filter;
    let mut titled = by("Robin");
    titled.title = Some("z".repeat(2_990));
    let step = Step::set(filter, "set.cutoff", 400.0);
    let made = &mut desk.song.made;
    let long = made.stage.edit(vec![step], Ask::agent(titled));
    let long = long.unwrap().unwrap().number;
    let next = made.set(filter, "set.kind", "High", "Kim");
    let outline = desk.look(&[]);
    assert!(
        outline.contains(&format!("\n#{long} Robin: zzz")),
        "{outline}"
    );
    assert!(outline.contains(&format!("\n#{next} Kim: ")), "{outline}");
}

/// Everything a reply left out is still unseen after it, and seen after the replies that show it.
#[test]
fn what_a_cut_reply_left_out_is_not_seen() {
    let mut made = large(1, 1, 700);
    let records = made.song().records();
    let clip = records.of(Kind::Clip).next().unwrap().0;
    let filter = records
        .of(Kind::Node)
        .find(|(_, node)| node.get("is").and_then(Value::text) == Some("filter"));
    let filter = filter.unwrap().0;
    let curve = made.make(
        Kind::Curve,
        [("node", filter.into()), ("setting", "cutoff".into())],
    );
    let steps = (0..700).map(|n| {
        let id = made.stage.make_steps(|song| song.new_id(Kind::Point));
        let fields = [
            ("in", curve.into()),
            ("at", quarters(f64::from(n))),
            ("value", 400.0.into()),
            ("then", "line".into()),
        ];
        Step::make(id, fields)
    });
    let steps = steps.collect();
    made.edit(steps, "Robin");
    let code = "let a = 1;\n".repeat(1_000);
    let player = made.make(
        Kind::Player,
        [
            ("name", "Rain".into()),
            ("on", clip.into()),
            ("code", code.as_str().into()),
            ("seed", 1i64.into()),
            ("by", "Robin".into()),
        ],
    );
    let me = who("me");
    let song = made.song();
    for (thing, kind, field) in [(clip, Kind::Note, "pitch"), (curve, Kind::Point, "value")] {
        let mut seen = Seen::kept(0, 0);
        let reply = read_song(&made, &mut seen, false, &[&thing.to_string()], None).unwrap();
        let (text, _) = reply.split_once("\n\nCut here, ").unwrap();
        let shown = text.lines().skip(1).count();
        let all: Vec<Id> = song.records().naming_of(thing, kind).collect();
        let is_seen = |seen: &Seen, id: &Id| seen.unseen(song, &me, *id, field).is_none();
        let count = all.iter().filter(|id| is_seen(&seen, id)).count();
        assert_eq!(count, shown, "{reply}");
        assert!((1..all.len()).contains(&count));
        assert!(seen.unseen_in(song, &me, thing).is_some());
        follow(&made, &mut seen, &[&thing.to_string()], None);
        assert!(all.iter().all(|id| is_seen(&seen, id)));
    }
    let mut seen = Seen::kept(0, 0);
    let reply = read_song(&made, &mut seen, false, &[&player.to_string()], None).unwrap();
    assert!(reply.contains("which look can't show yet"), "{reply}");
    assert!(seen.unseen(song, &me, player, "code").is_some());
}

#[test]
fn a_name_with_quotes_is_right_in_the_calls_of_an_outline() {
    // With the first the clips are left out, and with the second tracks are too.
    for (tracks, clips) in [(24, 7), (200, 0)] {
        let mut made = large(tracks, clips, 1);
        let records = made.song().records();
        let all: Vec<Id> = in_order(records, Kind::Track);
        for id in all.into_iter().filter(|id| *id != Id::MAIN) {
            let name = format!("{} \"b\"", made.song().records().name(id).unwrap());
            made.set(id, "name", name.as_str(), "Robin");
        }
        let mut seen = Seen::from_now(made.song());
        let outline = read_song(&made, &mut seen, false, &[], None).unwrap();
        let (_, call) = outline.rsplit_once("look {").unwrap();
        let call = format!("{{{call}");
        let mut call = serde_json::Deserializer::from_str(&call).into_iter();
        let call: serde_json::Value = call.next().unwrap().unwrap();
        let name = call["at"][0].as_str().unwrap();
        read_song(&made, &mut seen, false, &[name], None).unwrap();
    }
}

#[test]
fn a_cut_reply_never_asks_for_more_than_look_takes() {
    let mut made = Made::new();
    let track = made.track("Bass", 1.0);
    // Without names they go by their ids, which are so short that very many fit in a call.
    let steps = (0..400).map(|_| {
        let id = made.stage.make_steps(|song| song.new_id(Kind::Node));
        let fields = [
            ("in", track.into()),
            ("is", "filter".into()),
            ("name", "".into()),
            ("on", true.into()),
        ];
        Step::make(id, fields)
    });
    let steps = steps.collect();
    made.edit(steps, "Robin");
    let mut seen = Seen::from_now(made.song());
    let reply = read_song(&made, &mut seen, false, &["bass"], None).unwrap();
    let calls = calls(&reply);
    let [(names, None)] = &calls[..] else {
        panic!("{reply}");
    };
    assert_eq!(names.len(), 50, "{reply}");
    let left = reply.split(" and then the ").nth(1);
    let left = left.and_then(|left| left.split(' ').next()?.parse::<usize>().ok());
    assert!(left.is_some_and(|left| left > 150), "{reply}");
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let next = read_song(&made, &mut seen, false, &names, None).unwrap();
    assert!(
        next.starts_with(names[0]) || next.contains(names[0]),
        "{next}"
    );
}

/// The clips go first, and what others changed gets less room, but the text about the song is all there.
#[test]
fn the_text_about_the_song_is_never_cut() {
    let mut made = large(24, 7, 1);
    let mut seen = Seen::from_now(made.song());
    let tracks: Vec<Id> = in_order(made.song().records(), Kind::Track);
    for (n, id) in tracks.iter().cycle().take(60).enumerate() {
        let name = format!("{n} {}", "y".repeat(150));
        made.set(*id, "name", name.as_str(), "Robin");
    }
    let text = format!("Begins.\n{}\nEnds.", "x".repeat(1_986));
    made.set(Id::SONG, "about", text.as_str(), "Robin");
    let marked = format!("> Begins.\n> {}\n> Ends.\n", "x".repeat(1_986));
    let says = read_song(&made, &mut seen.clone(), false, &[], None).unwrap();
    assert!(says.contains(&marked), "{says}");
    assert!(says.contains("which your next look goes on with"), "{says}");
    let says = read_song(&made, &mut seen, false, &["song"], None).unwrap();
    assert!(says.contains(&marked), "{says}");
}
