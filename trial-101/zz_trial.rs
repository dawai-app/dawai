//! Throwaway, from the reviewer. Each prints what it finds, so that one run shows all of it.
use super::page::LONGEST;
use super::*;
use crate::names::Names;
use crate::test_song::{Made, by, name_of, quarters, small, who};
use song::{Id, Kind, Step, Value};
use stage::Ask;

fn ask(made: &Made, seen: &mut Seen, at: &[&str], bars: Option<&str>) -> Result<String, Refusal> {
    let room = Room {
        stage: &made.stage,
        is_playing: false,
        while_playing: false,
        at: made.stage.now().song,
        here: &[],
        name_of: &|who| name_of(who),
    };
    let asked = Asked {
        at: at.iter().map(|n| n.to_string()).collect(),
        bars: bars.map(str::to_string),
        is_first: false,
    };
    read(&room, &who("me"), seen, &asked)
}

fn tail(text: &str) -> String {
    let n = text.chars().count();
    text.chars().skip(n.saturating_sub(330)).collect()
}

/// The first call a cut reply gives.
fn next_call(reply: &str) -> Vec<(Vec<String>, Option<String>)> {
    let Some((_, rest)) = reply.split_once("\nCut here, ") else {
        return vec![];
    };
    rest.match_indices("look {")
        .map(|(n, _)| {
            let mut v = serde_json::Deserializer::from_str(&rest[n + 5..])
                .into_iter::<serde_json::Value>();
            let v = v.next().unwrap().unwrap();
            let names = v["at"].as_array().unwrap().iter();
            (
                names.map(|x| x.as_str().unwrap().to_string()).collect(),
                v["bars"].as_str().map(str::to_string),
            )
        })
        .collect()
}

#[test]
fn a_outline_with_many_macros() {
    for (macros, each) in [(8, 8), (16, 8), (20, 20)] {
        let mut made = Made::new();
        let mut filters = vec![];
        for n in 0..each {
            let track = made.track(&format!("Long track name {n}"), n as f64);
            filters.push(made.bass(track)[2]);
        }
        for m in 0..macros {
            let id = made.node(Id::SONG, "macro", &format!("Macro {m}"));
            for f in &filters {
                made.moved(id, *f, "cutoff", 12.0);
            }
        }
        let mut seen = Seen::from_now(made.song());
        let n = ask(&made, &mut seen, &[], None).unwrap().chars().count();
        println!("TRIAL macros {macros} x {each}: outline {n} of {LONGEST}");
    }
}

#[test]
fn b_track_with_a_large_patch() {
    for n in [10, 40, 80, 160] {
        let mut made = Made::new();
        let track = made.track("Bass", 1.0);
        for k in 0..n {
            let [voice, ..] = made.bass(track);
            made.set(voice, "name", format!("Voice number {k}"), "Robin");
        }
        let mut seen = Seen::from_now(made.song());
        let reply = ask(&made, &mut seen, &["bass"], None).unwrap();
        let again = next_call(&reply);
        println!(
            "TRIAL patch of {n} boxes: {} chars, starts {:?}, next {:?}",
            reply.chars().count(),
            reply.chars().take(60).collect::<String>(),
            again.iter().map(|(a, b)| (a.first().cloned(), a.len(), b.clone())).collect::<Vec<_>>()
        );
    }
}

#[test]
fn c_a_bar_with_many_notes() {
    let mut made = Made::new();
    let track = made.track("Bass", 1.0);
    let clip = made.clip(track, "Roll", 0.0, 8.0, 8.0);
    let mut steps = vec![];
    for n in 0..700 {
        let id = made.stage.make_steps(|song| song.new_id(Kind::Note));
        steps.push(Step::make(
            id,
            [
                ("in", clip.into()),
                ("at", quarters(n as f64 / 200.0)),
                ("pitch", (36 + n % 24i64).into()),
                ("len", quarters(0.25)),
                ("vel", 96i64.into()),
            ],
        ));
    }
    made.edit(steps, "Robin");
    let mut seen = Seen::from_now(made.song());
    let (mut names, mut bars) = (vec!["bass/roll".to_string()], None::<String>);
    for turn in 0..4 {
        let at: Vec<&str> = names.iter().map(String::as_str).collect();
        let reply = ask(&made, &mut seen, &at, bars.as_deref()).unwrap();
        println!("TRIAL roll {turn}: {}", tail(&reply).lines().last().unwrap());
        let Some((n, b)) = next_call(&reply).into_iter().next() else { break };
        (names, bars) = (n, b);
    }
}

#[test]
fn d_a_long_title() {
    for long in [2_000, 2_990, 3_500, 7_000] {
        let mut s = small();
        let mut seen = Seen::from_now(s.made.song());
        let mut titled = by("Robin");
        titled.title = Some("x".repeat(long));
        let step = Step::set(s.filter, "set.cutoff", 400.0);
        s.made.stage.edit(vec![step], Ask::agent(titled)).unwrap();
        for look in 0..3 {
            let r = ask(&s.made, &mut seen, &[], None).unwrap();
            println!(
                "TRIAL title of {long}, look {look}: told {}, goes on {}, {} chars",
                r.contains("xxxx"),
                r.contains("goes on with"),
                r.chars().count()
            );
        }
    }
}

#[test]
fn e_names_that_are_words_of_look() {
    for word in ["Samples", "Macros", "Log", "Players", "Waiting", "Main", "Song", "In", "Out"] {
        let mut made = Made::new();
        let id = made.track(word, 1.0);
        let name = Names::new(made.song().records()).name(id);
        let mut seen = Seen::from_now(made.song());
        let r = ask(&made, &mut seen, &[&name], None);
        let r = r.map_or_else(|no| format!("REFUSED {}", no.wrong), |r| r.lines().next().unwrap().to_string());
        println!("TRIAL track {word} ({id}) is called {name:?} and look gives: {r}");
    }
}

#[test]
fn f_bars_and_several_things() {
    let mut made = Made::new();
    let track = made.track("Bass", 1.0);
    for c in 0..3 {
        let clip = made.clip(track, &format!("Part {c}"), c as f64 * 128.0, 128.0, 128.0);
        let mut steps = vec![];
        for n in 0..480 {
            let id = made.stage.make_steps(|song| song.new_id(Kind::Note));
            steps.push(Step::make(id, [
                ("in", clip.into()),
                ("at", quarters(n as f64 / 4.0)),
                ("pitch", (36 + n % 24i64).into()),
                ("len", quarters(0.25)),
                ("vel", 96i64.into()),
            ]));
        }
        made.edit(steps, "Robin");
    }
    let mut seen = Seen::from_now(made.song());
    let r = ask(&made, &mut seen, &["bass/part 0", "bass/part 1", "bass/part 2"], Some("1-24")).unwrap();
    println!("TRIAL several with bars 1-24: {}", tail(&r).lines().last().unwrap());
}

/// Whoever read a thing in full, to the last call it was given, has seen all that goes with it.
#[test]
fn g_what_was_read_in_full_counts_as_seen() {
    let mut s = small();
    let me = who("me");
    let feed = s.made.track("Other", 7.0);
    let [voice, ..] = s.made.bass(feed);
    // Another track's sound goes into Bass.
    let ends = [("from", Value::Id(feed)), ("tap", "after".into()), ("to", s.bass.into())];
    s.made.make(Kind::Cable, ends);
    let _ = voice;
    let records = s.made.song().records();
    let ids: Vec<Id> = records.iter().map(|(id, _)| id).collect();
    for id in ids {
        let mut seen = Seen::up_to(0);
        let mut todo = vec![(vec![id.to_string()], None::<String>)];
        let mut turns = 0;
        while let Some((names, bars)) = todo.pop() {
            let at: Vec<&str> = names.iter().map(String::as_str).collect();
            let r = ask(&s.made, &mut seen, &at, bars.as_deref()).unwrap();
            todo.extend(next_call(&r));
            turns += 1;
            if turns > 40 { break; }
        }
        let song = s.made.song();
        if seen.unseen_in(song, &me, id).is_some() {
            let left: Vec<String> = song.records().taken_with(id).into_iter()
                .filter(|one| {
                    let mut only = seen.clone();
                    only = { only.has_listed(0); only };
                    let made = song.made_by(*one).is_some_and(|_| true);
                    made && song.records().get(*one).unwrap().fields().any(|(f, _)| {
                        only.unseen(song, &me, *one, &f.to_string()).is_some()
                    })
                })
                .map(|one| {
                    let r = song.records().get(one).unwrap();
                    let f: Vec<String> = r.fields().map(|(f, v)| format!("{f}={v}")).collect();
                    format!("{one}[{}]", f.join(" "))
                })
                .collect();
            println!("TRIAL {id} ({}) read in full, still unseen: {}", song.records().name(id).unwrap_or("-"), left.join(", "));
        }
    }
}

/// Something may only count as seen if what the agent read says it. Changes a random song a step at a time; if a thing
/// reads just as it did before, but the change to it counts as seen, the agent was never told.
#[test]
fn h_nothing_counts_as_seen_that_was_not_said() {
    use std::collections::{BTreeMap, HashMap};
    let mut silent: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut tried = 0;
    for seed in 0..12 {
        let mut dice = song::random::Dice::new(100 + seed);
        let mut made = Made::new();
        let mut before: HashMap<Id, String> = HashMap::new();
        let mut fields: HashMap<(Id, String), String> = HashMap::new();
        for _ in 0..70 {
            let listed = Seen::from_now(made.song());
            let steps = made.stage.make_steps(|song| song::random::allowed(song, &mut dice));
            let _ = made.stage.edit(steps, Ask::person(by("Robin")));
            let ids: Vec<Id> = made.song().records().iter().map(|(id, _)| id).collect();
            for id in ids {
                let mut seen = listed.clone();
                let Ok(text) = ask(&made, &mut seen, &[&id.to_string()], None) else { continue };
                let song = made.song();
                let now: Vec<(String, String)> = song.records().get(id).unwrap().fields()
                    .map(|(f, v)| (f.to_string(), v.to_string())).collect();
                for (f, v) in now {
                    let old = fields.insert((id, f.clone()), v.clone());
                    let Some(old) = old.filter(|old| *old != v) else { continue };
                    tried += 1;
                    let told_later = seen.unseen(song, &who("me"), id, &f).is_some();
                    if before.get(&id) == Some(&text) && !told_later {
                        let one = silent.entry(format!("{}.{f}", id.kind())).or_default();
                        one.0 += 1;
                        one.1 = format!("{id}: {old} -> {v}: {}", text.chars().take(200).collect::<String>());
                    }
                }
                before.insert(id, text);
            }
        }
    }
    println!("TRIAL {tried} changes tried");
    for (f, (n, s)) in silent { println!("TRIAL silent {f} x{n}, such as {s}"); }
}

/// Every name in a random song finds its thing through `look` itself, also for songs with names from this list.
#[test]
fn i_curves_and_clip_bars() {
    let mut s = small();
    let mut seen = Seen::from_now(s.made.song());
    for (at, bars) in [("bass/answer", "8"), ("bass/answer", "99"), ("bass.level", "3"), ("bass/filter", "2-3"),
        ("song.tempo", "1"), ("verse", ""), ("section@5", ""), ("BASS@3", ""), ("bass/voice/saw", ""), ("bass.name", ""), ("n9999", ""), ("", ""), ("bass/", ""), ("@", ""), (".", ""), ("bass@0", ""), ("bass@99999999999", ""), ("bass@1|1e9", "")] {
        let b = Some(bars).filter(|b| !b.is_empty());
        let r = ask(&s.made, &mut seen, &[at], b);
        println!("TRIAL {at:?} {bars:?} => {}", r.map_or_else(|n| format!("NO {} / {}", n.wrong, n.fix), |t| t).replace('\n', " // "));
    }
    s.made.set(s.bass, "name", "A \"b\" \\ c", "Robin");
    println!("TRIAL {}", ask(&s.made, &mut seen, &["a \"b\" \\ c/answer"], None).unwrap().lines().next().unwrap());
}
