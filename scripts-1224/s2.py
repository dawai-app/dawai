exec(open('/work/edit.py').read().split("m='crates/mac/'")[0])
S='crates/stage/src/'
sub(S+'stage.rs',[
("""        let mut left = { self.unlisted.iter() }.filter(|n| !landing.has_found(**n));
        if let Some(next) = left.next().copied() {
            let more = left.next().is_some();
            landing.lacks(next);
            if more {
                return true;
            }
        }
""","""        let mut left = self.unlisted.iter().filter(|n| !landing.has_found(**n));
        if let Some(next) = left.next().copied() {
            landing.lacks(next);
            return true;
        }
"""),
])
sub(S+'settle.rs',[
("""        let begins_again = !landed.is_empty() && held.iter().any(|n| self.unlisted.contains(n));
""","""        let begins_again = |n: &u64| self.unlisted.contains(n) && self.landing.has_passed(*n);
        let begins_again = held.iter().any(begins_again);
"""),
])
sub(S+'landing.rs',[
("""    /// Whether the answer is only one""","""    /// Whether something has landed or been taken back since this was asked for.
    pub fn has_passed(&self, number: u64) -> bool {
        self.looks.get(&number).is_some_and(|look| look.passed)
    }

    /// Whether the answer is only one"""),
])
