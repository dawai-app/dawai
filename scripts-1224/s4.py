exec(open('/work/edit.py').read().split("m='crates/mac/'")[0])
T='crates/stage/tests/'
sub(T+'moments.rs',[
("use common::{all_nodes, by};","use common::both::finish;\nuse common::{all_nodes, by};"),
("""    assert_eq!(landed[0].edits, numbers);
    let waiting = t.stage.waiting();
""","""    assert_eq!(landed[0].edits, numbers);
    finish(&mut t.stage);
    let waiting = t.stage.waiting();
"""),
])
sub(T+'common/both.rs',[
("            1 => true, // not even one, so nothing may count on it\n","            // Not even one, so nothing may count on it.\n            1 => self.halfway.clone().work_on_the_list(),\n"),
])
E='crates/stage/examples/speed.rs'
sub(E,[
("""/// The same with 50 edits that wait""","""/// Works out the list, a little at a time.
fn list(stage: &mut Stage) {
    let mut times = vec![];
    let started = Instant::now();
    loop {
        let began = Instant::now();
        let more = stage.work_on_the_list();
        times.push(began.elapsed().as_secs_f64() * 1e3);
        if !more {
            break;
        }
    }
    println!(
        "{:70} {:.3} ms in {} pieces, the longest {:.3} ms",
        "  and then the list",
        started.elapsed().as_secs_f64() * 1e3,
        times.len(),
        times.iter().copied().fold(0.0, f64::max)
    );
}

/// The same with 50 edits that wait"""),
("""    assert!(stage.waiting().iter().all(|w| w.held));
""","""    list(&mut stage);
    assert!(stage.waiting().iter().all(|w| w.held && !w.loading.is_empty()));
"""),
("""    took("a person moves another note, which lands", || {
        let to = Value::Time(Ticks(199 * 240 + 3));
        let other = vec![Step::set(notes[399], "at", to)];
        let other = stage.edit(other, Ask::person(by("person"))).unwrap();
        assert!(other.unwrap().landed.is_some());
    });
    took("one recording loads", || {
        stage.loaded("49.wav");
    });
""","""    list(&mut stage);
    let move_another = |stage: &mut Stage, by_much: i64| {
        let to = Value::Time(Ticks(199 * 240 + by_much));
        let other = vec![Step::set(notes[399], "at", to)];
        let other = stage.edit(other, Ask::person(by("person"))).unwrap();
        assert!(other.unwrap().landed.is_some());
    };
    took("a person moves another note, which lands", || {
        move_another(&mut stage, 3);
    });
    list(&mut stage);
    // A stream of moves that never stops, with one piece of the list after each. A list has come when what it needs is
    // told: nothing is loaded here, so only a new recording changes what's told.
    let (mut moves, mut between, mut last) = (0, vec![], Instant::now());
    let started = Instant::now();
    while started.elapsed().as_secs_f64() < 5.0 {
        moves += 1;
        move_another(&mut stage, 3 + moves % 100);
        let before = stage.lists();
        stage.work_on_the_list();
        if stage.lists() > before {
            between.push(last.elapsed().as_secs_f64());
            last = Instant::now();
        }
    }
    println!(
        "  {moves} moves in a stream of 5 s: {} whole lists, at most {:.3} s apart",
        between.len(),
        between.iter().copied().fold(0.0, f64::max)
    );
    move_another(&mut stage, 3);
    took("one recording loads before any of the list is worked out", || {
        stage.loaded("49.wav");
    });
    list(&mut stage);
"""),
])
