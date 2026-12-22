//! Free for every node: nothing here names one.
use kit::*;
#[test] fn every_setting_matters_and_levels_are_sane() { let _ = nodes::lfo::Shape::Sine; assert!(NODES.len() >= 2);
    for d in NODES { for s in d.settings { let base = Try::node(d.id).sound(0.5).pulsing();
        let (a, b) = (base.set(s.id, s.lo).go(400), base.set(s.id, s.hi * 0.93).go(400)); let (a, b) = if s.choices.is_empty() { (a, b) } else { (base.set(s.id, 0.0).go(400), base.set(s.id, s.hi).go(400)) };
        assert!(a.iter().chain(&b).all(|x| x.1.is_finite() && x.1.abs() <= 1.0 && x.2.is_finite() && x.2.abs() < 16.0), "{}.{}", d.id, s.id);
        assert!(a.iter().zip(&b).any(|(x, y)| (x.1 - y.1).abs() + (x.2 - y.2).abs() > 1e-3), "{}.{} does nothing", d.id, s.id); } } }
#[test] fn listing() { for d in NODES { println!("{}  {} -> {:?}\n  {}", d.id, d.takes.join(", "), d.gives, d.about); for s in d.settings { let def = (s.default)(); println!("  {:<10} {:<22} {:<8} {}", s.id, if s.choices.is_empty() { format!("{} {} to {}", s.unit, s.lo, s.hi) } else { s.choices.join(", ") }, if s.choices.is_empty() { def.to_string() } else { s.choices[def as usize].into() }, s.help); } } }
