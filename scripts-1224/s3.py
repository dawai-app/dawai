exec(open('/work/edit.py').read().split("m='crates/mac/'")[0])
T='crates/stage/tests/'
sub(T+'sessions.rs',[
("use common::moments::","use common::both::Both;\nuse common::moments::"),
("    dice: Dice,\n    stage: Stage,\n","    dice: Dice,\n    stage: Both,\n"),
("            stage: Stage::new(song, RATE),\n","            stage: Both::new(Stage::new(song, RATE), seed),\n"),
("""        assert_eq!(self.stage.waiting(), [], "stuck");
""","""        assert_eq!(self.stage.waiting(), [], "stuck");
        self.stage.is_the_same();
        for (what, n) in [
            ("asked for something with the list unfinished", self.stage.interrupted),
            ("landed with the list unfinished", self.stage.landed_halfway),
        ] {
            *counts.entry(what.into()).or_default() += n;
        }
"""),
("""        "refused: gone by",
    ] {""","""        "refused: gone by",
        "landed with the list unfinished",
    ] {"""),
("""        assert!(total.contains_key(what), "no session had: {what}");""","""        assert!(total.get(what).is_some_and(|n| *n > 0), "no session had: {what}");"""),
])
sub(T+'common/mod.rs',[("pub mod moments;\n","pub mod both;\npub mod moments;\n")])
sub(T+'moments.rs',[
("""        let all = self.stage.waiting();
""","""        let mut stage = self.stage.clone();
        finish(&mut stage);
        let all = stage.waiting();
"""),
])
