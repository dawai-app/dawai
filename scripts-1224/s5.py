exec(open('/work/edit.py').read().split("m='crates/mac/'")[0])
S='crates/stage/src/stage.rs'
sub(S,[
("""    /// How often that has begun again before it was finished.
    pub(crate) begun_again: usize,
""","""    /// How often that has begun again before it was finished.
    pub(crate) begun_again: usize,
    /// How often it has been finished.
    lists: u64,
"""),
("            begun_again: 0,\n","            begun_again: 0,\n            lists: 0,\n"),
("""        // It's whole, so everybody is told at once.
        self.begun_again = 0;
""","""        if self.unlisted.is_empty() {
            return false;
        }
        // It's whole, so everybody is told at once.
        self.begun_again = 0;
        self.lists += 1;
"""),
("""    /// Everything that's waiting, the next to land first.""","""    /// How often everything that held edits wait for has been worked out. When it's one more, there's a new whole list.
    pub fn lists(&self) -> u64 {
        self.lists
    }

    /// Everything that's waiting, the next to land first."""),
])
