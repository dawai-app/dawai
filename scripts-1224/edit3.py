exec(open('/work/edit.py').read().split("m='crates/mac/'")[0])
sub('crates/mac/tests/settles.rs',[("""    // The first samples are too quiet to say exactly where they are.
    let apart = beat(&sound[198..]) - beat(&last[last.len() - 2..]);
    assert!((0.0..0.006).contains(&apart), "{apart} beats apart");
""","""    // The 100th sample, because the first are too quiet to say exactly where they are. A place is kept as a whole tick,
    // 0.00104 of a beat. The block that was played and never heard is 0.00145, and mustn't be missing.
    let apart = beat(&sound[198..]) - beat(&last[last.len() - 2..]) - 100.0 / 24_000.0;
    assert!((-0.0002..0.0012).contains(&apart), "{apart} beats off");
""")])
