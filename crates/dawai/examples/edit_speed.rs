//! How long one change holds up the song's thread while the song plays: a knob, a tempo, and what agents send. And how long
//! `hear` takes.
//! `cargo run --release -p dawai --example edit_speed`, with `-- moving` only where the settings are that something moves, with
//! `-- turns` only a group that's started again, with `-- keep` only Keep, with `-- keep-curves` only Keep of clips whose
//! automation is written out, with `-- keep-moved` only Keep of settings that were moved, with `-- bars` only bars put into
//! the song and taken out, with `-- recorded` only knob moves that are recorded, with `-- tries` only an agent's private try,
//! with `-- guest` only a sound that a person tries, and with `-- drag` only 64 volumes that move in one drag.
use dawai::{FIRST, Moves, OpenSong, first_song};
use serde_json::{Value as Json, json};
use song::{
    Along, By, ClipAt, CopyBars, CurveOf, Ends, Id, Kind, MovePoint, Part, PutPoints,
    ReplaceStretch, RowAt, Song, SongDraft, Step, Value, Who,
};
use stage::{
    Act, Ask, Asked, CantKeep, KeepPress, Loops, NoteTool, Refused, Stage, ToKeep, When, Which,
    WhichBars,
};
use std::time::Instant;
use time::Ticks;
use tools::Call;

fn by() -> By {
    By::new(&Who::new("p1"), 0, 1)
}

/// So many tracks of ten nodes, each with a clip of four notes that goes round for 64 bars.
fn large(tracks: usize) -> Result<Song, String> {
    let mut song = Song::new(translator::nodes());
    for order in 0..tracks {
        let (track, steps) = song.new_track(&format!("Track {order}"), 1, order as f64);
        edit(&mut song, steps)?;
        let mute = song.records().own_node(track, Part::Mute);
        let mute = mute.ok_or("a track has a mute")?;
        let mut steps = vec![];
        let mut make = |kind, fields: &[(&'static str, Value)]| {
            let id = song.new_id(kind);
            steps.push(Step::make(id, fields.to_vec()));
            id
        };
        let mut nodes = vec![];
        let all = ["notes", "saw", "filter", "level", "level", "level", "level"];
        for (i, is) in all.into_iter().enumerate() {
            let holder = if i == 1 || i == 2 { nodes[0] } else { track };
            let fields = [
                ("in", holder.into()),
                ("is", is.into()),
                ("name", is.into()),
                ("on", true.into()),
            ];
            nodes.push(make(Kind::Node, &fields));
        }
        let mut cable = |from: Id, to: Id, into: &'static str| {
            let ends = [
                ("from", from.into()),
                ("to", to.into()),
                ("into", into.into()),
            ];
            make(Kind::Cable, &ends)
        };
        cable(nodes[1], nodes[2], "sound");
        cable(nodes[2], nodes[0], "out");
        let mut last = nodes[0];
        for next in nodes[3..].iter().copied().chain([mute]) {
            cable(last, next, "sound");
            last = next;
        }
        let beats = Ticks::from_quarters;
        let clip = [
            ("in", track.into()),
            ("name", "Clip".into()),
            ("at", beats(0.0).into()),
            ("for", beats(256.0).into()),
            ("loop", beats(4.0).into()),
            ("from", beats(0.0).into()),
        ];
        let clip = make(Kind::Clip, &clip);
        for i in 0..4 {
            let note = [
                ("in", clip.into()),
                ("at", beats(f64::from(i)).into()),
                ("len", beats(0.5).into()),
                ("pitch", (40 + i64::from(i)).into()),
                ("vel", 90i64.into()),
            ];
            make(Kind::Note, &note);
        }
        edit(&mut song, steps)?;
    }
    Ok(song)
}

fn edit(song: &mut Song, steps: Vec<Step>) -> Result<(), String> {
    let went = song.edit(steps, by());
    went.map(drop).map_err(|no| no.to_string())
}

/// Plays it and changes this field again and again. In milliseconds: the middle one and the worst.
fn takes(song: &Song, id: Id, field: &'static str, values: [f64; 2]) -> Result<[f64; 2], String> {
    let mut open = OpenSong::new(song.clone(), Moves::Steps);
    open.play()?;
    let mut took = vec![];
    for i in 0..40 {
        // A tenth of a second, so the one before is there.
        open.go_on(4_800, |_| {})?;
        let step = Step::set(id, field, values[i % 2]);
        let began = Instant::now();
        let went = open.edit(vec![step], Ask::person(by()));
        took.push(began.elapsed().as_secs_f64() * 1_000.0);
        went.map_err(|no| no.to_string())?;
    }
    if let Some(why) = open.how_are_you().refused {
        return Err(why);
    }
    took.sort_by(f64::total_cmp);
    Ok([took[took.len() / 2], took[took.len() - 1]])
}

/// The same for an edit that a window asks for: it's put together in a draft first, and then done. This is what it does there,
/// each time on the song as it was. In milliseconds: the draft, and all of it, both in the middle and at worst.
fn windows(
    song: &Song,
    times: usize,
    act: impl Fn(&mut SongDraft, usize) -> Result<(), song::Refusal>,
) -> Result<[f64; 4], String> {
    let (mut drafts, mut alls) = (vec![], vec![]);
    for i in 0..times {
        let mut open = OpenSong::new(song.clone(), Moves::Steps);
        open.play()?;
        open.go_on(4_800, |_| {})?;
        let began = Instant::now();
        let steps = open.make_steps(|song| {
            let mut draft = song.draft();
            act(&mut draft, i).map(|()| draft.done().0)
        });
        let steps = steps.map_err(|no| no.to_string())?;
        drafts.push(began.elapsed().as_secs_f64() * 1_000.0);
        let went = open.edit(steps, Ask::person(by()));
        alls.push(began.elapsed().as_secs_f64() * 1_000.0);
        went.map_err(|no| no.to_string())?;
    }
    drafts.sort_by(f64::total_cmp);
    alls.sort_by(f64::total_cmp);
    let (middle, last) = (times / 2, times - 1);
    Ok([drafts[middle], drafts[last], alls[middle], alls[last]])
}

/// Every track with a curve of 100 points on its filter.
fn with_curves(song: &Song) -> Result<Song, String> {
    let mut song = song.clone();
    let all = song.records().of(Kind::Node);
    let filters = all.filter(|(_, node)| node.get("is") == Some(&"filter".into()));
    for filter in filters.map(|(id, _)| id).collect::<Vec<_>>() {
        let curve = song.new_id(Kind::Curve);
        let fields: [(&str, Value); 2] = [("node", filter.into()), ("setting", "cutoff".into())];
        let mut steps = vec![Step::make(curve, fields)];
        for i in 0..100 {
            let fields: [(&str, Value); 4] = [
                ("in", curve.into()),
                ("at", Ticks::from_quarters(f64::from(i)).into()),
                ("value", (300.0 + f64::from(i % 7) * 100.0).into()),
                ("then", "line".into()),
            ];
            steps.push(Step::make(song.new_id(Kind::Point), fields));
        }
        edit(&mut song, steps)?;
    }
    Ok(song)
}

/// How long it takes to say where all of those are: 30 times a second while a window is open.
fn moving(song: &Song) -> Result<(usize, [f64; 2]), String> {
    let mut open = OpenSong::new(with_curves(song)?, Moves::Steps);
    open.play()?;
    // And an agent's edit waits that gives each of 500 nodes another level.
    let levels = open.stage().song().records().of(Kind::Node);
    let levels = levels.filter(|(_, node)| node.get("is") == Some(&"level".into()));
    let levels = levels.map(|(id, _)| Step::set(id, "set.level", -33.0));
    let levels: Vec<Step> = levels.take(500).collect();
    let later = Ask::agent(By::new(&Who::new("a1"), 0, 1)).at(When::AtBar(900));
    open.edit(levels, later).map_err(|no| format!("{no:?}"))?;
    let (mut each, mut many) = (vec![], 0);
    for _ in 0..40 {
        open.go_on(4_800, |_| {})?;
        let (all, long) = took(|| link::Dawai::moving(&mut open));
        many = all.len();
        each.push(long);
    }
    each.sort_by(f64::total_cmp);
    Ok((many, [each[each.len() / 2], each[each.len() - 1]]))
}

/// Plays for this many bars and launches a row every four, first one and then the other. So every four bars of every track are
/// a clip of their own. Each clip of the timeline gets `more` notes besides. At 400 beats a minute, so that it's soon played: a keep takes as long at any tempo.
///
/// With `sweeps` each clip in the grid has eight points a bar, and a note of each changes while it plays, so both are written out.
fn a_jam(song: &Song, bars: i64, more: i64, sweeps: bool) -> Result<OpenSong, String> {
    let mut song = song.clone();
    let tempo = song.records().of(Kind::Tempo).next();
    let tempo = tempo.ok_or("it has a tempo")?.0;
    edit(&mut song, vec![Step::set(tempo, "bpm", 400.0)])?;
    let mut draft = song.draft();
    let tracks = draft.records().of(Kind::Track).map(|(id, _)| id);
    let tracks: Vec<Id> = tracks.filter(|id| *id != Id::MAIN).collect();
    let mut rows = vec![];
    for name in ["One", "Two"] {
        let mut row = RowAt::New(name.into());
        let mut launches = vec![];
        for track in tracks.iter().copied() {
            let on = draft.records().naming_of(track, Kind::Clip).next();
            let on = on.ok_or("each track has a clip")?;
            let to = ClipAt::Grid { track, row };
            let copies = draft.copy_clips(&[(on, to)]);
            let clip = copies.map_err(|no| no.to_string())?[0];
            let is_in = draft.records().value(clip, "row").and_then(|row| row.id());
            row = RowAt::In(is_in.ok_or("it's in a row")?);
            if sweeps {
                sweeps_in(&mut draft, track, clip)?;
            }
            launches.push(Act::Launch { clip });
        }
        rows.push(launches);
    }
    let steps = draft.steps().to_vec();
    drop(draft);
    edit(&mut song, steps)?;
    if more > 0 {
        fills_the_timeline(&mut song, more)?;
    }
    let mut open = OpenSong::new(song, Moves::Steps);
    open.play()?;
    for four in 0..bars / 4 {
        let launch = rows[four as usize % 2].clone();
        let ask = Ask::person(by()).at(When::Now);
        let played = launch.clone();
        open.cue("it", launch, ask).map_err(|no| no.to_string())?;
        // Four bars are 16 beats, of 7,200 samples each.
        for piece in 0..24 {
            if sweeps && piece == 8 {
                changes_a_note(&mut open, &played, four)?;
            }
            open.go_on(4_800, |_| {})?;
        }
    }
    open.go_on(480, |_| {})?;
    Ok(open)
}

fn sweeps_in(draft: &mut SongDraft, track: Id, clip: Id) -> Result<(), String> {
    let records = draft.records();
    let filter = records.of(Kind::Node).find(|(id, node)| {
        node.get("is") == Some(&"filter".into()) && records.track_of(*id) == Some(track)
    });
    let of = CurveOf {
        node: filter.ok_or("each track has a filter")?.0,
        setting: "cutoff".into(),
        clip: Some(clip),
    };
    let points = (0..8).map(|n| song::Timed {
        at: Ticks::from_quarters(f64::from(n) / 2.0),
        value: (300.0 + f64::from(n) * 100.0).into(),
        line: true,
    });
    let put = PutPoints {
        of,
        points: points.collect(),
        jump: false,
    };
    draft.put_points(put).map(drop).map_err(|no| no.to_string())
}

fn changes_a_note(open: &mut OpenSong, launched: &[Act], four: i64) -> Result<(), String> {
    let records = open.stage().song().records();
    let clips = launched.iter().filter_map(|act| match act {
        Act::Launch { clip } => records.naming_of(*clip, Kind::Note).next(),
        _ => None,
    });
    let steps = clips.map(|note| Step::set(note, "pitch", 60 + four % 12));
    let ask = Ask::person(by()).at(When::Now);
    let went = open.edit(steps.collect(), ask);
    went.map(drop).map_err(|no| no.to_string())
}

/// The fastest of some tries, and the middle one.
fn of_some(mut all: Vec<f64>) -> String {
    all.sort_by(f64::total_cmp);
    format!("{:.1} ({:.1})", all[0], all[all.len() / 2])
}

fn of_all(mut all: Vec<f64>) -> String {
    all.sort_by(f64::total_cmp);
    let [middle, most] = [all[all.len() / 2], all[all.len() - 1]];
    format!(
        "{middle:.2} ms in the middle, {most:.2} at worst, of {}",
        all.len()
    )
}

fn words(no: &dyn std::fmt::Debug) -> String {
    format!("{no:?}").chars().take(120).collect()
}

/// How long it takes to ask for a keep of the last so many bars, and how many of them fit. Asking changes nothing, so each try is
/// like the first.
fn asks_to_keep(open: &mut OpenSong, bars: usize) -> (String, Option<usize>) {
    let new = KeepPress::New(ToKeep {
        bars: WhichBars::Last(bars),
        moment: open.stage().now().running,
        at: None,
    });
    let mut all = vec![];
    let mut said = String::new();
    let mut fits = None;
    for _ in 0..5 {
        let (keep, ask) = took(|| open.would_press(&new));
        all.push(ask);
        fits = match &keep {
            Ok(keep) => Some(keep.bars),
            Err(CantKeep::TooMuch { bars }) => Some(*bars),
            Err(_) => None,
        };
        said = match keep {
            Ok(keep) => format!("{} bars", keep.bars),
            Err(no) => format!("refused, {}", words(&no)),
        };
    }
    (format!("{bars} bars: {} ms, {said}", of_some(all)), fits)
}

/// Does a keep of so many bars, and changes it for another place. Only once: what's done stays in the log, and the next one
/// has to walk back over it.
fn keeps(open: &mut OpenSong, bars: usize) -> Result<String, String> {
    let had = open.stage().song().records().of(Kind::Note).count();
    let new = KeepPress::New(ToKeep {
        bars: WhichBars::Last(bars),
        moment: open.stage().now().running,
        at: None,
    });
    let (did, does) = took(|| open.keep(&new, Ask::person(by())));
    let (keep, asked) = did.map_err(|no| words(&no))?;
    let has = open.stage().song().records().of(Kind::Note).count();
    // After everything that's there.
    let other = KeepPress::Instead {
        of: asked.number,
        bars: WhichBars::Last(bars),
        at: Some(Ticks(keep.until.0 + 3_840 * 400)),
    };
    let (would, asks) = took(|| open.would_press(&other));
    would.map_err(|no| words(&no))?;
    let (did, changes) = took(|| open.keep(&other, Ask::person(by())));
    let number = did.map_err(|no| words(&no))?.1.number;
    let (undone, undoes) = took(|| open.undo(number, Ask::person(by())));
    undone.map_err(|no| no.to_string())?;
    if let Some(why) = open.how_are_you().refused {
        return Err(why);
    }
    Ok(format!(
        "{} bars, {} notes more: to do {does:.1} ms, to ask for a change {asks:.1}, to change it {changes:.1}, to undo that {undoes:.1}",
        keep.bars,
        has - had
    ))
}

/// Makes the clip on each track's timeline one that never goes round, with so many notes more. A keep that cuts it copies those
/// after the cut.
fn fills_the_timeline(song: &mut Song, many: i64) -> Result<(), String> {
    let clips = song.records().of(Kind::Clip);
    let clips: Vec<_> = clips
        .filter_map(|(id, clip)| Some((id, clip.get("for")?.time()?)))
        .collect();
    let mut steps = vec![];
    for (clip, long) in clips {
        if many > 0 {
            steps.push(Step::set(clip, "loop", long));
        }
        for n in 0..many {
            let fields: [(&'static str, Value); 5] = [
                ("in", clip.into()),
                ("at", Ticks(long.0 / many * n).into()),
                ("pitch", 60.into()),
                ("len", Ticks(60).into()),
                ("vel", 100.into()),
            ];
            steps.push(Step::make(song.new_id(Kind::Note), fields));
        }
    }
    edit(song, steps).map(|_| ())
}

/// A jam of so many bars: how long it takes to ask for each of these, and to do the longest that fits, nine times.
fn says_keeps(
    what: &str,
    song: &Song,
    (played, more): (i64, i64),
    all: &[usize],
    sweeps: bool,
) -> Result<(), String> {
    let (open, long) = took(|| a_jam(song, played, more, sweeps));
    let mut open = open?;
    println!(
        "{what}, {played} bars played, which took {:.0} s",
        long / 1_000.0
    );
    let mut longest = None;
    for bars in all {
        let (said, fits) = asks_to_keep(&mut open, *bars);
        println!("{what}, to ask for {said}");
        longest = longest.max(fits);
    }
    let longest = longest.ok_or("none of them can be kept")?;
    for nth in 1..=9 {
        println!("{what}, keep {nth}: {}", keeps(&mut open, longest)?);
    }
    // The log now has nine keeps, nine changes and nine undos to walk back over.
    let (said, _) = asks_to_keep(&mut open, longest);
    println!("{what}, after those, to ask for {said}");
    Ok(())
}

/// The cutoff of each track's filter.
fn filters(song: &Song) -> Vec<Id> {
    let all = song.records().of(Kind::Node);
    let all = all.filter(|(_, node)| node.get("is") == Some(&"filter".into()));
    all.map(|(id, _)| id).collect()
}

/// To ask for a keep, and to do it. Each time it's undone, so that the next is like it but for a longer log.
fn times_a_keep(
    what: &str,
    open: &mut OpenSong,
    at: Option<Ticks>,
    bars: usize,
) -> Result<(), String> {
    let new = KeepPress::New(ToKeep {
        bars: WhichBars::Last(bars),
        moment: open.stage().now().running,
        at,
    });
    let (mut asks, mut does) = (vec![], vec![]);
    let mut wrote = 0;
    for _ in 0..7 {
        let (would, ask) = took(|| open.would_press(&new));
        wrote = would.map_err(|no| words(&no))?.moved.len();
        let (did, does_it) = took(|| open.keep(&new, Ask::person(by())));
        let number = did.map_err(|no| words(&no))?.1.number;
        open.undo(number, Ask::person(by()))
            .map_err(|no| no.to_string())?;
        asks.push(ask);
        does.push(does_it);
    }
    println!(
        "{what}, {bars} bars, {wrote} settings: to ask {} ms, to do {} ms",
        of_some(asks),
        of_some(does)
    );
    Ok(())
}

/// Every filter has automation in the arrangement, 20 points over 64 bars. While the bars that are kept play, a hundred edits land,
/// of what's stored and of points in turn.
fn says_keeps_elsewhere(song: &Song) -> Result<(), String> {
    let mut song = song.clone();
    let filters = filters(&song);
    let mut draft = song.draft();
    for (n, node) in filters.iter().enumerate() {
        let points = (0..20).map(|i| song::Timed {
            at: Ticks(3_840 * 64 / 20 * i + n as i64),
            value: (300.0 + (i * 137 % 900) as f64).into(),
            line: true,
        });
        let of = CurveOf {
            node: *node,
            setting: "cutoff".into(),
            clip: None,
        };
        let points = points.collect();
        let put = PutPoints {
            of,
            points,
            jump: false,
        };
        draft.put_points(put).map_err(|no| no.to_string())?;
    }
    let steps = draft.steps().to_vec();
    drop(draft);
    edit(&mut song, steps)?;
    let points: Vec<Id> = song.records().of(Kind::Point).map(|(id, _)| id).collect();
    let mut open = OpenSong::new(song, Moves::Steps);
    open.play()?;
    // A bar is 96,000 samples at 120 beats a minute, so these are a little more than 7 bars.
    for n in 0..100 {
        open.go_on(6_800, |_| {})?;
        let step = match n % 2 {
            0 => Step::set(filters[n], "set.cutoff", 500.0 + n as f64),
            _ => Step::set(points[n * 31], "value", 400.0 + n as f64),
        };
        let ask = Ask::person(by()).at(When::Now);
        open.edit(vec![step], ask).map_err(|no| no.to_string())?;
    }
    open.go_on(6_800, |_| {})?;
    for bars in [6, 7] {
        let went = times_a_keep(
            "200 tracks, somewhere else",
            &mut open,
            Some(Ticks(3_840 * 400)),
            bars,
        );
        if let Err(no) = went {
            println!("{bars} bars: {no}");
        }
    }
    Ok(())
}

/// Ten hands turn all the time. There are as many places as in ten minutes at 60 a second, but closer together, so that they're soon
/// played: how many there are is what counts.
fn says_keeps_of_knobs(song: &Song) -> Result<(), String> {
    let mut song = song.clone();
    let tempo = song.records().of(Kind::Tempo).next();
    let tempo = tempo.ok_or("it has a tempo")?.0;
    edit(&mut song, vec![Step::set(tempo, "bpm", 400.0)])?;
    let filters = filters(&song);
    let mut open = OpenSong::new(song, Moves::Steps);
    open.play()?;
    for n in 0..36_000 {
        for (i, node) in filters.iter().take(10).enumerate() {
            let to = 1_000.0 + 700.0 * (f64::from(n) / (40.0 + i as f64)).sin();
            let to = Step::set(*node, "set.cutoff", to);
            link::Dawai::turns(&mut open, vec![to], Ask::person(by()))
                .map_err(|no| no.to_string())?;
        }
        open.go_on(240, |_| {})?;
    }
    times_a_keep("200 tracks, ten knobs", &mut open, None, 16)
}

/// Changes a first keep for one that cuts every track's clip, after so many edits. With `waits` an agent's change waits on one of
/// those clips, so both are tried on a copy of the stage first.
fn says_a_change_that_cuts(what: &str, song: &Song, edits: usize) -> Result<(), String> {
    for waits in [false, true, false, true] {
        let mut open = a_jam(song, 16, 0, false)?;
        let records = open.stage().song().records();
        let note = records.of(Kind::Note).find(|(note, _)| {
            let clip = records.get(*note).and_then(|note| note.owner());
            clip.is_some_and(|clip| records.value(clip, "at").is_some())
        });
        let note = note.ok_or("a clip of the timeline has a note")?.0;
        for n in 0..edits {
            let vel = Step::set(note, "vel", 1 + n as i64 % 100);
            let ask = Ask::person(by()).at(When::Now);
            open.edit(vec![vel], ask).map_err(|no| words(&no))?;
        }
        let bars = WhichBars::Last(7);
        let new = KeepPress::New(ToKeep {
            bars,
            moment: open.stage().now().running,
            at: Some(Ticks(3_840 * 400)),
        });
        let first = open.keep(&new, Ask::person(by()));
        let of = first.map_err(|no| words(&no))?.1.number;
        if waits {
            let ask = Ask::agent(By::new(&Who::new("a1"), 0, 1)).at(When::FourBars);
            let asked = open.edit(vec![Step::set(note, "pitch", 50)], ask);
            asked.map_err(|no| words(&no))?;
        }
        let (_, copies) = took(|| open.stage().clone());
        let at = Some(Ticks(3_840 * 40));
        let press = KeepPress::Instead { of, bars, at };
        let (did, changes) = took(|| open.keep(&press, Ask::person(by())));
        let landed = did.map_err(|no| words(&no))?.1.landed;
        println!(
            "{what}, after {edits} edits, {}: to change a keep of 7 bars {changes:.1} ms, and {} landed. A copy of the stage alone takes {copies:.1} ms",
            if waits {
                "a change waits"
            } else {
                "nothing waits"
            },
            landed.map_or(0, |landed| landed.edits.len()),
        );
    }
    Ok(())
}

/// An agent's call, and how long it took in milliseconds.
fn asks(
    open: &mut dyn tools::Dawai,
    tool: fn(&mut Call) -> Result<String, tools::Refusal>,
    fields: Json,
) -> Result<f64, String> {
    let mut call = Call {
        by: &Who::new("a1"),
        name: "Juniper",
        is_new: true,
        fields: fields.as_object().ok_or("it's an object")?,
        here: &[],
        dawai: open,
    };
    let began = Instant::now();
    let said = tool(&mut call);
    let took = began.elapsed().as_secs_f64() * 1_000.0;
    said.map(|_| took).map_err(|no| no.to_string())
}

/// `hear` for these bars: how long it held up the song in milliseconds, how long all of it took in seconds, and the first line.
fn hears(song: &Song, bars: &str) -> Result<(f64, f64, String), String> {
    let mut open = OpenSong::new(song.clone(), Moves::Steps);
    asks(&mut open, tools::look, json!({}))?;
    let fields = json!({"bars": bars});
    let mut call = Call {
        by: &Who::new("a1"),
        name: "Juniper",
        is_new: true,
        fields: fields.as_object().ok_or("it's an object")?,
        here: &[],
        dawai: &mut open,
    };
    let began = Instant::now();
    let later = tools::hear(&mut call).map_err(|no| no.to_string())?;
    let held = began.elapsed().as_secs_f64() * 1_000.0;
    let said = later(&|| Ok(())).unwrap_or_else(|no| no.to_string());
    let first = said.lines().next().unwrap_or_default().to_string();
    Ok((held, began.elapsed().as_secs_f64(), first))
}

/// The same edit again and again while it plays, each undone before the next. The middle one and the worst.
fn agents(song: &Song, times: usize, steps: &Json) -> Result<[f64; 2], String> {
    let mut open = OpenSong::new(song.clone(), Moves::Steps);
    asks(&mut open, tools::look, json!({}))?;
    open.play()?;
    let mut took = vec![];
    for _ in 0..times {
        open.go_on(4_800, |_| {})?;
        took.push(asks(&mut open, tools::edit, json!({"steps": steps}))?);
        let newest = open.stage().song().since(0).next_back();
        let newest = newest.ok_or("it was an edit")?.number;
        let by = By::new(&Who::new("a1"), 0, 1);
        open.undo(newest, Ask::agent(by))
            .map_err(|no| no.to_string())?;
    }
    if let Some(why) = open.how_are_you().refused {
        return Err(why);
    }
    took.sort_by(f64::total_cmp);
    Ok([took[took.len() / 2], took[took.len() - 1]])
}

/// The song of an agent's call, that takes the time of each part. An edit is done on copies as well, to see how much of it is
/// the song alone, and the stage alone.
struct Timed {
    open: OpenSong,
    draft: f64,
    song: f64,
    /// The same steps, for `hear`: with a copy of the song, and everything put back.
    tried: f64,
    stage: f64,
    all: f64,
    measuring: f64,
}

fn took<T>(work: impl FnOnce() -> T) -> (T, f64) {
    let began = Instant::now();
    let done = work();
    (done, began.elapsed().as_secs_f64() * 1_000.0)
}

impl tools::Dawai for Timed {
    fn stage(&self) -> &Stage {
        self.open.stage()
    }

    fn playback(&self) -> tools::Playback {
        tools::Dawai::playback(&self.open)
    }

    fn people(&self) -> Vec<tools::Someone> {
        tools::Dawai::people(&self.open)
    }

    fn joins(&mut self, who: &Who, name: &str) {
        tools::Dawai::joins(&mut self.open, who, name);
    }

    fn draft(&mut self, make: &mut dyn FnMut(&mut Song)) {
        self.draft += took(|| tools::Dawai::draft(&mut self.open, make)).1;
    }

    fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        // All of this is only for measuring, and is taken off again.
        let own = took(|| {
            let mut song = self.open.stage().song().clone();
            let (same, by) = (steps.clone(), ask.by.clone());
            self.song = took(|| song.edit(same, by)).1;
            let mut song = self.open.stage().song().clone();
            let same = steps.clone();
            self.tried = took(|| song.as_if(same)).1;
            let mut stage = self.open.stage().clone();
            let (same, as_well) = (steps.clone(), ask.clone());
            self.stage = took(|| stage.edit(same, as_well)).1;
        });
        self.measuring = own.1;
        let (went, all) = took(|| self.open.edit(steps, ask));
        self.all = all;
        went
    }

    fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        self.open.undo(number, ask)
    }

    fn is_loaded(&self, sample: Id) -> bool {
        tools::Dawai::is_loaded(&self.open, sample)
    }

    fn recording(&self, file: &str) -> Result<tools::Recording, tools::NotHere> {
        tools::Dawai::recording(&self.open, file)
    }

    fn works(&mut self, job: Box<dyn FnOnce() + Send>) -> Result<(), String> {
        tools::Dawai::works(&mut self.open, job)
    }

    fn render(
        &mut self,
        song: song::Records,
        what: tools::ToHear,
        listens: tools::Listens,
    ) -> Result<(), String> {
        tools::Dawai::render(&mut self.open, song, what, listens)
    }

    fn take_seen(&mut self, who: &Who) -> Option<tools::Seen> {
        tools::Dawai::take_seen(&mut self.open, who)
    }

    fn keep_seen(&mut self, who: &Who, seen: tools::Seen) {
        tools::Dawai::keep_seen(&mut self.open, who, seen);
    }
}

/// Where the time of an agent's edit goes, each part the middle one of several.
fn parts(song: &Song, times: usize, steps: &Json) -> Result<String, String> {
    let mut open = OpenSong::new(song.clone(), Moves::Steps);
    asks(&mut open, tools::look, json!({}))?;
    open.play()?;
    let mut timed = Timed {
        open,
        draft: 0.0,
        song: 0.0,
        tried: 0.0,
        stage: 0.0,
        all: 0.0,
        measuring: 0.0,
    };
    let names = [
        "put together",
        "the song's rules",
        "the stage",
        "the plan",
        "seen before, and the reply",
        "and only tried, for `hear`",
    ];
    let mut each = names.map(|_| vec![]);
    for _ in 0..times {
        timed.open.go_on(4_800, |_| {})?;
        timed.draft = 0.0;
        let whole = asks(&mut timed, tools::edit, json!({"steps": steps}))?;
        let rest = whole - timed.measuring - timed.draft - timed.all;
        let these = [
            timed.draft,
            timed.song,
            timed.stage - timed.song,
            timed.all - timed.stage,
            rest,
            timed.tried,
        ];
        each.iter_mut()
            .zip(these)
            .for_each(|(all, one)| all.push(one));
        let newest = timed.open.stage().song().since(0).next_back();
        let newest = newest.ok_or("it was an edit")?.number;
        let by = By::new(&Who::new("a1"), 0, 1);
        let undone = timed.open.undo(newest, Ask::agent(by));
        undone.map_err(|no| no.to_string())?;
    }
    let middle = |mut all: Vec<f64>| {
        all.sort_by(f64::total_cmp);
        all[all.len() / 2]
    };
    let says = names
        .iter()
        .zip(each)
        .map(|(name, all)| format!("{name} {:.2}", middle(all)));
    Ok(says.collect::<Vec<_>>().join(", "))
}

/// A bass with three nodes in its box and eight settings.
fn bass() -> Json {
    json!([
        {"add": "track", "name": "New bass"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "new bass", "set": {"play": "Mono", "release": "80 ms"}, "inside": [
            {"is": "saw", "set": {"level": "-12 dB"}},
            {"is": "filter", "set": {"kind": "Low", "cutoff": "300 Hz", "resonance": "25 %"}},
            {"is": "envelope", "set": {"decay": "250 ms", "sustain": "20 %"}}]},
        {"connect": "new bass/envelope", "to": "new bass/filter.cutoff", "by": "+36 st"},
        {"add": "clip", "to": "new bass", "name": "Line", "at": "1|1", "loop": "1 bar", "for": "64 bars", "notes": "1|1 C2 1"}
    ])
}

/// A clip with as many notes as one can be given at once, called Long. Its lines are those of the largest edit.
fn with_a_long_clip(song: &Song) -> Result<(Song, String), String> {
    let mut tracks = song
        .records()
        .of(Kind::Track)
        .filter(|(id, _)| *id != Id::MAIN);
    let track = tracks.next().ok_or("it has a track")?.0;
    let name = song.records().name(track).ok_or("it has a name")?;
    let mut song = song.clone();
    let clip = song.new_id(Kind::Clip);
    let beats = Ticks::from_quarters;
    let fields = [
        ("in", track.into()),
        ("name", "Long".into()),
        ("at", beats(4_000.0).into()),
        ("for", beats(256.0).into()),
        ("loop", beats(256.0).into()),
        ("from", beats(0.0).into()),
    ];
    let mut steps = vec![Step::make(clip, fields)];
    for n in 0..5_000i64 {
        let fields = [
            ("in", clip.into()),
            ("at", beats((n / 5) as f64 / 4.0).into()),
            ("len", beats(0.25).into()),
            ("pitch", (30 + n % 5 * 12).into()),
            ("vel", 90i64.into()),
        ];
        steps.push(Step::make(song.new_id(Kind::Note), fields));
    }
    edit(&mut song, steps)?;
    Ok((song, format!("{name}/Long")))
}

/// A clip that the next step of the same edit moves up.
fn made_and_shaped(song: &Song) -> Result<Json, String> {
    let mut tracks = song
        .records()
        .of(Kind::Track)
        .filter(|(id, _)| *id != Id::MAIN);
    let track = tracks.next().ok_or("it has a track")?.0;
    let name = song.records().name(track).ok_or("it has a name")?;
    Ok(json!([
        {"add": "clip", "to": name, "name": "Answer", "at": "900|1", "for": "4 bars", "notes": "1|1 C2 1\n2|1 E2 1\n3|1 G2 1"},
        {"shape": format!("{name}/Answer"), "with": "octave up"}
    ]))
}

/// `Bass/Filter`: the first filter that has its name to itself on its track. Agents write names, and those cost more to find
/// than ids.
fn a_filter(song: &Song) -> Option<String> {
    let records = song.records();
    let called = |id: Id| {
        let mut on = id;
        while on.kind() == Kind::Node {
            on = records.get(on)?.get("in")?.id()?;
        }
        Some(format!("{}/{}", records.name(on)?, records.name(id)?))
    };
    let all: Vec<String> = (records.of(Kind::Node).map(|(id, _)| id))
        .filter_map(called)
        .collect();
    let mut filters = records
        .of(Kind::Node)
        .filter(|(_, node)| node.get("is") == Some(&"filter".into()));
    filters.find_map(|(id, _)| {
        let name = called(id)?;
        let same = all.iter().filter(|one| one.eq_ignore_ascii_case(&name));
        (same.count() == 1).then_some(name)
    })
}

/// As many steps and values as one edit can have, and this many notes.
fn largest(song: &Song, count: usize) -> Json {
    let records = song.records();
    // The final mix can share its name with something else.
    let tracks = records.of(Kind::Track).filter(|(id, _)| *id != Id::MAIN);
    let tracks: Vec<&str> = tracks.filter_map(|(id, _)| records.name(id)).collect();
    let names = tracks
        .iter()
        .flat_map(|name| [format!("{name}.level"), format!("{name}.pan")]);
    let names: Vec<String> = names.collect();
    let mut steps: Vec<Json> = vec![];
    let mut next = names.iter().cycle();
    for step in 0..49 {
        // Ten in each, and never one twice in a step. The rest of the 500 is in the clip.
        let some = next.by_ref().take(names.len().min(10));
        let set: serde_json::Map<String, Json> = some
            .map(|name| (name.clone(), json!(-1 - step % 7)))
            .collect();
        steps.push(json!({"set": set}));
    }
    let line = |n: usize| {
        let (bar, sixteenth, pitch) = (n / 80, n % 80 / 5, n % 5);
        let beat = 1.0 + sixteenth as f64 / 4.0;
        format!("{}|{beat} C{} .25", bar + 1, pitch + 1)
    };
    let notes: Vec<String> = (0..count).map(line).collect();
    steps.push(
        json!({"add": "clip", "to": tracks[0], "name": "Long", "at": "900|1",
        "loop": "64 bars", "for": "64 bars", "notes": notes.join("\n")}),
    );
    json!(steps)
}

fn says_moving(what: &str, song: &Song) -> Result<(), String> {
    let (many, [middle, worst]) = moving(song)?;
    println!(
        "{what}, where {many} settings with a curve are: {middle:.2} ms in the middle, {worst:.2} at worst"
    );
    Ok(())
}

/// A panel's knob in a window: a note tool on 5,000 notes, and each turn starts its group again. How long the 1st, 10th and
/// 30th turn take, and one more after someone else has changed something, the draft and the edit together, each in the middle and at worst of a few songs.
fn turns(song: &Song) -> Result<[(&'static str, [f64; 2]); 4], String> {
    const SONGS: usize = 5;
    let (long, _) = with_a_long_clip(song)?;
    let mut clips = long.records().of(Kind::Clip);
    let clip = clips.find(|(_, clip)| clip.get("name") == Some(&"Long".into()));
    let clip = clip.ok_or("it was just made")?.0;
    let tool = NoteTool::find("transpose").ok_or("it's one of dawai's")?;
    let mut took = vec![vec![]; 31];
    for _ in 0..SONGS {
        let mut open = OpenSong::new(long.clone(), Moves::Steps);
        open.play()?;
        for (turn, took) in took.iter_mut().enumerate() {
            open.go_on(4_800, |_| {})?;
            if turn == 30 {
                let other = By::new(&Who::new("p2"), 0, 1);
                let name = vec![Step::set(Id::SONG, "name", "Another")];
                let went = open.edit(name, Ask::person(other));
                went.map_err(|no| no.to_string())?;
            }
            let with = [("semitones", Value::from(1 + (turn % 12) as i64))];
            let began = Instant::now();
            let made = open.make_steps(|song| {
                let mut draft = song
                    .draft_again(&by().who, "panel")
                    .map_err(|no| no.to_string())?;
                let shaped = stage::shape(&mut draft, clip, &Which::All, tool, &with);
                shaped.map_err(|no| format!("{no:?}"))?;
                Ok::<_, String>(draft.done().0)
            });
            let ask = Ask::person(by()).in_group("panel").again();
            open.edit(made?, ask).map_err(|no| no.to_string())?;
            took.push(began.elapsed().as_secs_f64() * 1_000.0);
        }
    }
    let turns = [
        (1, "1"),
        (10, "10"),
        (30, "30"),
        (31, "31, after someone else's edit,"),
    ];
    Ok(turns.map(|(turn, called)| {
        let took = &mut took[turn - 1];
        took.sort_by(f64::total_cmp);
        (called, [took[SONGS / 2], took[SONGS - 1]])
    }))
}

/// Bars put into the whole song and taken out of it: every filter has a curve, and long clips are cut every four bars.
fn says_bars(what: &str, song: &Song) -> Result<(), String> {
    let quarters = Ticks::from_quarters;
    let mut song = with_curves(song)?;
    let mut draft = song.draft();
    let clips = draft.records().of(Kind::Clip);
    let clips: Vec<Id> = clips.map(|(id, _)| id).collect();
    for mut clip in clips {
        for bar in (4..64).step_by(4) {
            // Refused where this clip isn't.
            clip = draft
                .split_clip(clip, quarters(f64::from(bar * 4)))
                .unwrap_or(clip);
        }
    }
    let steps = draft.done().0;
    edit(&mut song, steps)?;
    let note = song.records().of(Kind::Note).next();
    let note = note.ok_or("it has a note")?.0;
    let long = quarters(16.0);
    // At the start all of it moves, and with bars that loop the song's place does too.
    for (from, waiting, puts_in, loops) in [
        (120.0, 0, true, false),
        (120.0, 0, false, false),
        (120.0, 50, true, false),
        (120.0, 50, false, false),
        (0.0, 0, true, false),
        (0.0, 0, true, true),
        (0.0, 0, false, true),
        (0.0, 50, true, true),
    ] {
        let [at, until] = [from, from + 16.0].map(quarters);
        let mut all = vec![];
        for _ in 0..10 {
            let mut open = OpenSong::new(song.clone(), Moves::Steps);
            if loops {
                let (from, to) = (quarters(32.0), quarters(48.0));
                let these = vec![Act::Loop(Loops::These { from, to })];
                let asked = open.cue("loop", these, Ask::person(by()));
                asked.map_err(|no| words(&no))?;
            }
            open.play()?;
            open.go_on(4_800, |_| {})?;
            let before = open.stage().now().song;
            for n in 0..waiting {
                let ask = Ask::agent(By::new(&Who::new("a1"), 0, 1)).at(When::FourBars);
                let asked = open.edit(vec![Step::set(note, "pitch", 40 + n)], ask);
                asked.map_err(|no| words(&no))?;
            }
            let began = Instant::now();
            let made = open.make_steps(|song| {
                let mut draft = song.draft();
                let done = match puts_in {
                    true => draft.insert_bars(at, long, &[]),
                    false => draft.remove_bars(at, until, &[]),
                };
                done.map(|()| draft.done())
            });
            let (steps, outcome) = made.map_err(|no| no.to_string())?;
            let (count, draft) = (steps.len(), began.elapsed());
            let mut ask = Ask::person(by());
            ask.moved_bars = outcome.moved_bars;
            let before_it = began.elapsed();
            // The same in the stage alone. What's left of the whole is the plan and handing it over.
            let mut stage = open.stage().clone();
            let (its, the_same) = (steps.clone(), ask.clone());
            let began = Instant::now();
            stage.edit(its, the_same).map_err(|no| words(&no))?;
            let alone = began.elapsed();
            let began = Instant::now();
            open.edit(steps, ask).map_err(|no| words(&no))?;
            let edited = before_it + began.elapsed();
            if loops && open.stage().now().song == before {
                return Err("the song's place didn't move with the loop".into());
            }
            // The plan, if the edit didn't make it already, and 10 ms of sound.
            let began = Instant::now();
            open.go_on(480, |_| {})?;
            all.push((edited, draft, count, alone, began.elapsed()));
        }
        all.sort();
        let ((middle, draft, count, alone, next), worst) = (all[5], all[9].0);
        let [middle, draft, alone, worst, next] =
            [middle, draft, alone, worst, next].map(|t| t.as_secs_f64() * 1_000.0);
        let plan = middle - draft - alone;
        let does = if puts_in { "put in" } else { "taken out" };
        let loops = if loops { ", with a loop" } else { "" };
        println!(
            "{what}, 4 bars {does} at beat {from}{loops}, {count} steps, {waiting} changes waiting: {middle:.1} ms in the middle, {worst:.1} at worst, of which the draft {draft:.1}, the song and the stage {alone:.1} and the plan {plan:.1}, and the next 10 ms of sound {next:.1}"
        );
    }
    Ok(())
}

fn says_turns(what: &str, song: &Song) -> Result<(), String> {
    for (turn, [middle, worst]) in turns(song)? {
        println!(
            "{what}, turn {turn} of a note tool on 5,000 notes: {middle:.2} ms in the middle, {worst:.2} at worst"
        );
    }
    Ok(())
}

/// A hand on 64 volumes, with the song playing and then with an edit landing before each move. The most a list of requests takes is
/// 1,024, so what doesn't fit has to come with a plan: at the end the player has to be quiet.
fn says_a_large_drag(what: &str, song: &Song) -> Result<(), String> {
    let records = song.records();
    let tracks: Vec<Id> = records.of(Kind::Track).map(|(id, _)| id).collect();
    let level = |track: &Id| records.own_node(*track, Part::Level);
    let levels: Vec<Id> = tracks.iter().filter_map(level).collect();
    let to = |db: f64| {
        levels
            .iter()
            .take(64)
            .map(move |id| Step::set(*id, "set.level", db))
    };
    let drag = || Ask::person(by()).in_group("drag");
    let no = |no: Refused| no.to_string();
    for how in ["nothing else", "an edit before each", "recorded"] {
        let while_edits = how == "an edit before each";
        let (mut turns, mut lets_go, mut others) = (vec![], vec![], vec![]);
        for _ in 0..5 {
            let mut open = OpenSong::new(song.clone(), Moves::Steps);
            link::Dawai::records(&mut open, how == "recorded", by()).map_err(no)?;
            open.play()?;
            open.go_on(4_800, |_| {})?;
            for n in 0..60 {
                if while_edits {
                    let other = levels[100 + n % 50];
                    let step = Step::set(other, "set.pan", (n % 7) as f64);
                    let (went, took) = took(|| open.edit(vec![step], Ask::person(by())));
                    went.map_err(no)?;
                    others.push(took);
                }
                let all = to(-(n as f64) / 2.0).collect();
                let (went, took) = took(|| link::Dawai::turns(&mut open, all, drag()));
                went.map_err(no)?;
                turns.push(took);
                open.go_on(480, |_| {})?;
            }
            let all = to(-30.0).collect();
            let (went, took) = took(|| link::Dawai::lets_go(&mut open, all, drag()));
            went.map_err(no)?.ok_or("it's an edit")?;
            lets_go.push(took);
        }
        println!(
            "{what}, 64 volumes in one drag, {how}: a turn {}",
            of_all(turns)
        );
        println!("{what}, letting go of them: {}", of_all(lets_go));
        if while_edits {
            println!("{what}, each of those edits: {}", of_all(others));
        }
    }
    // More than fits: 40 moves of 64 before the player asks for anything, and all of the song's own volumes go off.
    let all: Vec<Vec<Id>> = levels.chunks(64).map(<[Id]>::to_vec).collect();
    let mut open = OpenSong::new(song.clone(), Moves::Steps);
    open.play()?;
    open.go_on(48_000, |_| {})?;
    let began = Instant::now();
    for n in 1..=10 {
        for (i, some) in all.iter().enumerate() {
            let to = some
                .iter()
                .map(|id| Step::set(*id, "set.level", -6.0 * f64::from(n)));
            let drag = Ask::person(by()).in_group(&format!("drag {i}"));
            link::Dawai::turns(&mut open, to.collect(), drag).map_err(no)?;
        }
    }
    let took = began.elapsed().as_secs_f64() * 1_000.0 / (10 * all.len()) as f64;
    open.go_on(48_000, |_| {})?;
    let mut loudest = 0.0f32;
    open.go_on(48_000, |piece| {
        let all = piece.as_flattened().iter();
        loudest = all.fold(loudest, |most, x| x.abs().max(most));
    })?;
    println!(
        "{what}, more than the player has room for: {took:.2} ms a turn, and then at most {loudest}"
    );
    match loudest < 0.001 {
        true => Ok(()),
        false => Err("a volume that was turned off is still heard".into()),
    }
}

/// A person tries a sound that isn't in the song: the first key, the next on the same sound, and one on another.
fn says_a_sound(what: &str, song: &Song) -> Result<(), String> {
    for playing in [false, true] {
        let mut open = OpenSong::new(song.clone(), Moves::Steps);
        if playing {
            open.play_aloud()?;
        }
        open.go_on(48_000, |_| {})?;
        let keys = [
            ("first", "saw"),
            ("again", "saw"),
            ("another sound", "pluck"),
            ("another", "kick"),
        ];
        for (note, (key, id)) in keys.into_iter().enumerate() {
            let sound = link::TrySound {
                of: link::Of::Sound(id),
                pitch: None,
                velocity: 100,
            };
            let since = Instant::now();
            link::Dawai::try_sound(&mut open, (1, note as u64), sound)?;
            let took = since.elapsed().as_secs_f64() * 1e3;
            println!("{what}, playing: {playing}, {key}: {took:.1} ms");
            open.go_on(48_000, |_| {})?;
        }
    }
    Ok(())
}

/// A private try of about as many steps as one can have: the longest that one call holds up the song.
fn says_tries(what: &str, song: &Song) -> Result<(), String> {
    let mut open = OpenSong::new(song.clone(), Moves::Steps);
    asks(&mut open, tools::look, json!({}))?;
    open.play()?;
    let notes = |from: usize, count: usize| {
        let line = |i: usize| {
            format!(
                "{}|{} C{} .1",
                i / 64 + 1,
                (i % 16) as f64 / 4.0 + 1.0,
                i / 16 % 4 + 1
            )
        };
        let all: Vec<String> = (from..from + count).map(line).collect();
        all.join("\n")
    };
    let first = json!([{"add": "clip", "to": "Track 0", "name": "Many", "at": "101|1", "loop": "80 bars", "for": "80 bars",
        "notes": notes(0, 2_400)}]);
    let more = json!([{"notes": "Track 0/Many", "also": notes(2_400, 2_400)}]);
    let all = [
        (
            "2,400 notes in a new try",
            json!({"try": "a", "steps": first}),
        ),
        ("2,400 more", json!({"try": "a", "steps": more})),
        (
            "one set in that one",
            json!({"try": "a", "steps": [{"set": {"Track 1.level": "-3 dB"}}]}),
        ),
    ];
    for (does, fields) in all {
        println!(
            "{what}, {does}: {:.1} ms",
            asks(&mut open, tools::edit, fields)?
        );
    }
    // Only the working out, which every call on a try begins with.
    let mut twin = song.clone();
    let mut draft = twin.draft();
    let track = draft.records().of(Kind::Track).map(|(id, _)| id);
    let track = track.filter(|id| *id != Id::MAIN).last().ok_or("a track")?;
    let quarters = Ticks::from_quarters;
    let clip = draft.new_id(Kind::Clip);
    let fields: [(&'static str, Value); 6] = [
        ("in", track.into()),
        ("name", "Many".into()),
        ("at", quarters(400.0).into()),
        ("for", quarters(400.0).into()),
        ("loop", quarters(400.0).into()),
        ("from", quarters(0.0).into()),
    ];
    let mut steps = vec![Step::make(clip, fields)];
    for i in 0..4_999 {
        let note: [(&'static str, Value); 5] = [
            ("in", clip.into()),
            ("at", quarters(f64::from(i / 16) / 4.0).into()),
            ("len", quarters(0.1).into()),
            ("pitch", (40 + i64::from(i % 16)).into()),
            ("vel", 90i64.into()),
        ];
        steps.push(Step::make(draft.new_id(Kind::Note), note));
    }
    drop(draft);
    let mut times: Vec<f64> = (0..15)
        .map(|_| took(|| twin.on_top(&[steps[..].into()], |_| ())))
        .map(|((fit, _), time)| {
            if fit.left_out.is_empty() {
                time
            } else {
                f64::NAN
            }
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!(
        "{what}, a try of 5,000 steps worked out: {:.1} ms in the middle, {:.1} at worst",
        times[7], times[14]
    );
    println!(
        "{what}, applied: {:.1} ms",
        asks(&mut open, tools::edit, json!({"apply": "a"}))?
    );
    Ok(())
}

/// A knob that moves for a minute while it's recorded, with 20 points of automation on every filter: the edit that writes that minute, and
/// one piece of 10 ms before it, recorded and not.
fn says_recorded(what: &str, song: &Song) -> Result<(), String> {
    let mut pieces = [vec![], vec![]];
    let mut writes = vec![];
    for round in 0..6 {
        let is_on = round % 2 == 1;
        let mut open = OpenSong::new(with_curves(song)?, Moves::Steps);
        let node = *filters(song).first().ok_or("it has a filter")?;
        link::Dawai::records(&mut open, is_on, by()).map_err(|no| no.to_string())?;
        open.play()?;
        let mut to = Step::set(node, "set.cutoff", 1_000.0);
        for n in 0..5_900 {
            let x = 1_000.0 + 700.0 * (f64::from(n) / 40.0).sin();
            to = Step::set(node, "set.cutoff", x);
            link::Dawai::turns(&mut open, vec![to.clone()], Ask::person(by()))
                .map_err(|no| no.to_string())?;
            let (went, took) = took(|| open.go_on(480, |_| {}));
            went?;
            pieces[usize::from(is_on)].push(took);
        }
        if is_on {
            let (went, took) =
                took(|| link::Dawai::lets_go(&mut open, vec![to], Ask::person(by())));
            went.map_err(|no| no.to_string())?
                .ok_or("it wrote something")?;
            writes.push(took);
        }
    }
    let [off, on] = pieces.map(of_all);
    println!(
        "{what}, the edit that writes a minute of it: {}",
        of_all(writes)
    );
    println!("{what}, 10 ms of playing with a hand on it: {off}");
    println!("{what}, the same while it's recorded: {on}");
    Ok(())
}

fn main() -> Result<(), String> {
    if std::env::args().any(|word| word == "recorded") {
        return says_recorded("200 tracks", &large(200)?);
    }
    let mut first = Song::new(translator::nodes());
    first_song(&mut first, FIRST)?;
    if std::env::args().any(|word| word == "moving") {
        says_moving("First song", &first)?;
        return says_moving("200 tracks", &large(200)?);
    }
    if std::env::args().any(|word| word == "keep") {
        let all = [8, 12, 16, 32, 64, 128, 296];
        says_keeps(
            "20 tracks of 2,000 notes",
            &large(20)?,
            (16, 2_000),
            &[8],
            false,
        )?;
        for (what, tracks) in [("10 tracks", 10), ("50 tracks", 50), ("200 tracks", 200)] {
            let song = large(tracks)?;
            says_keeps(what, &song, (16, 0), &[8], false)?;
            // At 200 tracks it takes three and a half minutes, and only 7 bars fit.
            if tracks < 200 {
                says_keeps(what, &song, (304, 0), &all, false)?;
            }
        }
        return Ok(());
    }
    if std::env::args().any(|word| word == "keep-curves") {
        let what = "20 tracks with sweeps";
        return says_keeps(what, &large(20)?, (32, 0), &[8, 16, 32], true);
    }
    if std::env::args().any(|word| word == "drag") {
        return says_a_large_drag("200 tracks", &large(200)?);
    }
    if std::env::args().any(|word| word == "keep-moved") {
        says_keeps_elsewhere(&large(200)?)?;
        return says_keeps_of_knobs(&large(200)?);
    }
    if std::env::args().any(|word| word == "keep-cuts") {
        return says_a_change_that_cuts("200 tracks", &large(200)?, 3_000);
    }
    if std::env::args().any(|word| word == "tries") {
        return says_tries("200 tracks", &large(200)?);
    }
    if std::env::args().any(|word| word == "guest") {
        says_a_sound("First song", &first)?;
        return says_a_sound("200 tracks", &large(200)?);
    }
    if std::env::args().any(|word| word == "bars") {
        says_bars("First song", &first)?;
        return says_bars("200 tracks", &large(200)?);
    }
    if std::env::args().any(|word| word == "turns") {
        return says_turns("200 tracks", &large(200)?);
    }
    for (what, song) in [("First song", &first), ("30 tracks", &large(30)?)] {
        for bars in ["1-8", "1-64"] {
            let (held, took, said) = hears(song, bars)?;
            println!(
                "{what}, hear {bars}: held up the song for {held:.2} ms, {took:.2} s in all. {said}"
            );
        }
    }
    for (what, song) in [("First song", first), ("200 tracks", large(200)?)] {
        let records = song.records();
        let is = |is: &str| {
            let mut all = records.of(Kind::Node);
            let found = all.find(|(_, node)| node.get("is") == Some(&is.into()));
            found.map(|(id, _)| id).ok_or("it has one")
        };
        let knob = takes(&song, is("filter")?, "set.cutoff", [500.0, 900.0])?;
        let tempo = records.of(Kind::Tempo).next().ok_or("it has a tempo")?.0;
        let tempo = takes(&song, tempo, "bpm", [120.0, 121.0])?;
        for (changed, [middle, worst]) in [("a knob", knob), ("the tempo", tempo)] {
            println!("{what}, {changed}: {middle:.2} ms in the middle, {worst:.2} at worst");
        }
        let filter = is("filter")?;
        let set = windows(&song, 40, |draft, i| {
            draft.step(Step::set(filter, "set.cutoff", [500.0, 900.0][i % 2]))
        })?;
        let tracks: Vec<Id> = records.of(Kind::Track).map(|(id, _)| id).collect();
        let quarters = Ticks::from_quarters;
        let bars = windows(&song, 10, |draft, _| {
            let copy = CopyBars {
                tracks: tracks.clone(),
                from: quarters(0.0),
                until: quarters(64.0 * 4.0),
                to: quarters(64.0 * 4.0),
                along: Along::Nothing,
                fills: vec![],
            };
            draft.copy_bars(copy).map(drop)
        })?;
        // A curve of 1,000 points, of which 200 are moved at once, and a take of a knob: 2,000 values that become few points.
        let of = CurveOf {
            node: filter,
            setting: "cutoff".into(),
            clip: None,
        };
        let timed = |i: usize| song::Timed {
            at: quarters(i as f64 / 8.0),
            value: (500.0 + (i % 50) as f64 * 10.0).into(),
            line: true,
        };
        let mut curved = song.clone();
        let mut draft = curved.draft();
        let put = PutPoints {
            of: of.clone(),
            points: (0..1_000).map(timed).collect(),
            jump: false,
        };
        let curve = draft.put_points(put).map_err(|no| no.to_string())?;
        let steps = draft.done().0;
        edit(&mut curved, steps)?;
        let curve = curve.ok_or("it has points")?;
        let points = curved.records().naming_of(curve, Kind::Point);
        let points: Vec<Id> = points.take(200).collect();
        let moves: Vec<MovePoint> = points
            .into_iter()
            .enumerate()
            .map(|(i, id)| MovePoint {
                id,
                at: Ticks(timed(i).at.0 + 60),
                value: 700.0.into(),
            })
            .collect();
        let moved = windows(&curved, 10, |draft, _| draft.move_points(&moves, false))?;
        let taken = windows(&curved, 10, |draft, _| {
            let change = ReplaceStretch {
                of: of.clone(),
                from: quarters(0.0),
                until: quarters(100.0),
                points: (0..2_000)
                    .map(|i| song::Timed {
                        at: quarters(i as f64 / 20.0),
                        ..timed(i)
                    })
                    .collect(),
                within: Some(0.01),
                ends: Ends::AsBefore,
            };
            draft.replace_stretch(change).map(drop)
        })?;
        for (asked, [draft, worst_draft, all, worst]) in [
            ("one set", set),
            ("64 bars copied", bars),
            ("200 of 1,000 points moved", moved),
            ("take of 2,000 values", taken),
        ] {
            println!(
                "{what}, a window's {asked}: {all:.2} ms in the middle, {worst:.2} at worst, of which the draft {draft:.2} and {worst_draft:.2}"
            );
        }
        says_moving(what, &song)?;
        if what == "200 tracks" {
            says_keeps(what, &song, (16, 0), &[8], false)?;
        }
        let cutoff = format!("{}.cutoff", a_filter(&song).ok_or("it has a filter")?);
        // The clip with the notes is the last step.
        let split = |whole: &Json| {
            let mut values = whole.as_array().cloned().unwrap_or_default();
            let notes = values.pop();
            (json!(values), json!([notes]))
        };
        let [some, whole] = [1_000, 2_500].map(|count| largest(&song, count));
        let (values, notes) = split(&whole);
        let set = json!([{"set": {cutoff: "777 Hz"}}]);
        for (edit, times, steps) in [
            ("one set", 40, set),
            ("a new bass", 40, bass()),
            ("a clip added and shaped", 40, made_and_shaped(&song)?),
            ("the largest edit", 10, whole),
            ("the same with 1,000 notes", 10, some.clone()),
            ("only 2,500 notes", 10, notes),
            ("only 1,000 notes", 10, split(&some).1),
            ("only the values", 10, values),
        ] {
            let [middle, worst] = agents(&song, times, &steps)?;
            println!(
                "{what}, an agent's {edit}: {middle:.2} ms in the middle, {worst:.2} at worst"
            );
            println!("    {}", parts(&song, times, &steps)?);
        }
        let (long, clip) = with_a_long_clip(&song)?;
        let up = json!([{"shape": clip, "with": "transpose", "amount": "+5 st"}]);
        let [middle, worst] = agents(&long, 10, &up)?;
        says_turns(what, &song)?;
        println!(
            "{what}, an agent's note tool on 5,000 notes: {middle:.2} ms in the middle, {worst:.2} at worst"
        );
    }
    Ok(())
}
