//! Free for every node: nothing here names one.
use kit::*;
fn music(t: f64) -> f32 { ((t * 130.0 * 6.283185).sin() * 0.4 + (t * 2900.0 * 6.283185).sin() * 0.1) as f32 * if t % 0.4 < 0.15 { 1.0 } else { 0.05 } }
fn takes(d: &Def, what: &str) -> bool { d.takes.contains(&what) }
fn differ(a: &Heard, b: &Heard) -> bool { a.sound.iter().zip(&b.sound).chain(a.control.iter().zip(&b.control)).any(|(x, y)| (x - y).abs() > 1e-3) }
fn sane(d: &Def, h: &Heard) {
    assert!(h.sound.iter().all(|x| x.is_finite() && x.abs() < 16.0), "{}: sound", d.id);
    assert!(h.control.iter().all(|x| x.is_finite() && x.abs() <= 1.001), "{}: control", d.id);
}
/// As its `test_with` says, with music coming in and a note half as long as the test.
fn base(d: &Def) -> Try { let _ = nodes::lfo::Shape::Sine; let mut t = Try::node(d.id); if takes(d, "sound") { t = t.wave(music); } if takes(d, "notes") { t = t.note(57.0, 1.0); } t }

#[test] fn every_setting_matters_and_levels_are_sane() {
    assert!(NODES.len() >= 9);
    for d in NODES { for s in d.settings {
        if s.unit == Unit::Sample { assert!(differ(&base(d).play(2.0), &base(d).no_sample(s.id).play(2.0)), "{}.{} does nothing", d.id, s.id); continue; }
        let high = if s.choices.is_empty() { s.lo + (s.hi - s.lo) * 0.93 } else { s.hi };
        let (a, b) = (base(d).set(s.id, s.lo).play(2.0), base(d).set(s.id, high).play(2.0));
        sane(d, &a); sane(d, &b);
        assert!(differ(&a, &b), "{}.{} does nothing", d.id, s.id);
    } }
}
#[test] fn everything_in_a_list_matters() {
    for d in NODES { for l in d.lists { for s in l.each.iter().filter(|s| s.unit != Unit::Sample) {
        let with = |x: f32| base(d).no_entries().entry(&[(s.id, x)]).note(60.0, 1.0).play(2.0);
        let (a, b) = (with(s.lo), with(s.hi));
        sane(d, &a); sane(d, &b);
        assert!(differ(&a, &b), "{}.{}: {} does nothing", d.id, l.id, s.id);
    } } }
}
#[test] fn what_can_be_moved_moves() {
    for d in NODES { for s in d.settings.iter().filter(|s| s.unit.moved() != Moved::Never) {
        let amount = if s.unit.moved() == Moved::ByTimes { 4.0 } else { (s.hi - s.lo).min(24.0) / 2.0 };
        let h = base(d).moves(s.id, amount, |t| if t < 0.3 { 0.9 } else { -0.9 }).play(2.0);
        sane(d, &h);
        assert!(differ(&h, &base(d).play(2.0)), "{}.{} can't be moved", d.id, s.id);
    } }
}
#[test] fn every_input_matters() {
    for d in NODES {
        if takes(d, "trigger") { assert!(differ(&base(d).trigger(1.0).play(2.0), &base(d).play(2.0)), "{}: trigger", d.id); }
        if takes(d, "notes") { assert!(differ(&base(d).note(57.0, 0.5).play(2.0), &base(d).play(2.0)) || differ(&base(d).note(64.0, 1.0).play(2.0), &base(d).play(2.0)), "{}: notes", d.id); }
    }
}
#[test] fn the_same_every_time() { for d in NODES { let (a, b) = (base(d).play(2.0), base(d).play(2.0)); assert!(a.sound == b.sound && a.control == b.control, "{}", d.id); } }
#[test] fn a_reused_voice_is_like_a_new_one() {
    for d in NODES.iter().filter(|d| d.runs == Runs::Either) {
        for t in [base(d), base(d).note(57.0, 4.0)] { let (new, used) = (t.play(1.0), t.reused().play(1.0));
            assert!(new.sound == used.sound && new.control == used.control, "{} still holds what the last note left in its voice. Forget it in `clear`", d.id); }
    }
}
#[test] fn one_note_never_changes_another() {
    for d in NODES.iter().filter(|d| d.runs == Runs::Either && takes(d, "notes")) { let t = base(d).note(57.0, 4.0); let alone = t.others_start(1e9).play(2.0);
        for when in [0.0, 0.7] { let h = t.others_start(when).play(2.0); assert!(alone.sound == h.sound && alone.control == h.control, "{}: another note starting changed this one", d.id); } }
}
#[test] fn a_control_that_moves_by_itself_has_a_depth() {
    for d in NODES.iter().filter(|d| d.gives == Gives::Control) { let h = base(d).play(2.0);
        if h.control.iter().any(|x| (x - h.control[0]).abs() > 1e-3) { assert!(d.settings.iter().any(|s| s.id == "depth"), "{} needs a depth", d.id); } }
}
#[test] fn it_is_as_late_as_it_says() {
    for d in NODES.iter().filter(|d| takes(d, "sound")) {
        let h = base(d).wave(|t| if t > 0.1 { 0.02 } else { 0.0 }).play(1.0);
        let late = h.sound.iter().position(|x| x.abs() > 1e-4).unwrap_or_else(|| panic!("{}: nothing came through, so there's no telling how late it is. Open it up in `test_with`", d.id)) as f32 - 4800.0;
        assert!((late - d.delays * 48.0).abs() < 3.0, "{}: {late} samples late", d.id);
    }
}
#[test] fn listing() {
    for d in NODES {
        println!("{}  {} -> {:?}{}{}{}\n  {}", d.id, d.takes.join(", "), d.gives, if d.fast { ", fast" } else { "" }, if d.runs == Runs::Once { ", once" } else { "" }, if d.delays > 0.0 { format!(", {} ms late", d.delays) } else { String::new() }, d.about);
        let line = |s: &Setting, i: &str| println!("{i}{:<10} {:<28} {:<8} {}", s.id, if s.choices.is_empty() { format!("{:?} {} to {}{}", s.unit, s.lo, s.hi, if s.fast { ", fast" } else { "" }) } else { s.choices.join(", ") }, if s.choices.is_empty() { (s.default)().to_string() } else { s.choices[(s.default)() as usize].into() }, s.help);
        for s in d.settings { line(s, "  "); }
        for l in d.lists { println!("  {}: a list. {}", l.id, l.help); for s in l.each { line(s, "    "); } }
        for w in d.shows { println!("  shows {} in {:?}: {}", w.id, w.unit, w.help); }
    }
}
