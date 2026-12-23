// Throwaway: appended to crates/tools/src/agents/tests.rs. Random songs from other Macs, renames, restarts, a failing disk.
#[test]
fn zz_random_names() {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    let sessions: u64 = std::env::var("ZZ").map_or(300, |n| n.parse().unwrap());
    let (mut renamed, mut failed, mut shared) = (0, 0, 0);
    for seed in 1..=sessions {
        let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut dice = move |n: usize| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % n as u64) as usize };
        let disk = Disk::default();
        let bad = Arc::new(AtomicBool::new(false));
        let open = |saved: Option<String>| {
            let (to, bad) = (disk.clone(), bad.clone());
            Agents::new(saved.as_deref(), move |t: &str| {
                if bad.load(Ordering::Relaxed) { return Err(io::Error::other("full")); }
                *to.lock().unwrap() = t.into(); Ok(())
            }).unwrap()
        };
        let mut agents = open(None);
        // Three songs. Each has people of its own, and other Macs add theirs.
        let mut songs: Vec<Vec<Someone>> = vec![vec![someone("p1", "Anna", &[])]; 3];
        let mut told: HashMap<(usize, String), Who> = HashMap::new();
        let mut n = 0;
        for _ in 0..60 {
            let s = dice(3);
            bad.store(dice(5) == 0, Ordering::Relaxed);
            match dice(10) {
                0 => { n += 1; let name = ["Juniper", "Moss", "Bassist", "FERN"][dice(4)];
                    if !songs[s].iter().any(|one| has(&one.name, &one.before, |o| same(o, name))) {
                        songs[s].push(someone(&format!("b{n}"), name, &[])); shared += 1;
                        told.retain(|(song, t), _| *song != s || !same(t, name)); // the song's goes first
                    } }
                1 => { let i = dice(songs[s].len()); n += 1;
                    if !songs[s][i].is_person { let new = format!("Name {n}"); let old = std::mem::replace(&mut songs[s][i].name, new); songs[s][i].before.push(old); renamed += 1; } }
                2 => { let saved = disk.lock().unwrap().clone(); agents = open((!saved.is_empty()).then_some(saved)); }
                _ => {
                    let mine: Vec<_> = { let mut k: Vec<_> = told.keys().filter(|k| k.0 == s).map(|k| k.1.clone()).collect(); k.sort(); k };
                    let me = match dice(3) { 0 => None, 1 if !mine.is_empty() => Some(mine[dice(mine.len())].clone()), _ => Some(["Moss", "bassist", "Fern", "Drums"][dice(4)].into()) };
                    match agents.come(me.as_deref(), &songs[s], Instant::now()) {
                        Err(_) => { assert!(bad.load(Ordering::Relaxed), "{seed}: refused {me:?} with a good disk"); failed += 1; }
                        Ok((asker, came)) => {
                            if let Some(me) = &me && let Some(who) = told.get(&(s, me.clone())) { assert_eq!(&asker.who, who, "{seed}: {me} is another one now"); }
                            let on_disk = read(&disk.lock().unwrap()).unwrap();
                            assert!(on_disk.iter().any(|a| a.who == asker.who), "{seed}: not on disk");
                            if came == Came::New { assert!(!songs[s].iter().any(|o| same(&o.name, &asker.name)), "{seed}"); }
                            if !songs[s].iter().any(|o| o.who == asker.who) { songs[s].push(Someone { who: asker.who.clone(), name: asker.name.clone(), before: vec![], is_person: false }); }
                            told.insert((s, asker.name.clone()), asker.who.clone());
                            if let Some(me) = me { told.insert((s, me), asker.who); }
                        }
                    }
                }
            }
        }
    }
    println!("sessions {sessions} renamed {renamed} refused {failed} from elsewhere {shared}");
}
