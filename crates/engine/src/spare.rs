//! Room for what a node is given, used again for every node and every block.
use crate::plan::{Entry, EntryValue};
use kit::engine::{Cell, Given, Row};

pub(crate) struct Spare<const V: usize> {
    given: Vec<Given<'static, V>>,
    cells: Vec<Cell<'static>>,
    rows: Vec<Row<'static>>,
}

impl<const V: usize> Spare<V> {
    /// For the most settings any node has, and the most values and entries in any list.
    pub fn new([settings, cells, rows]: [usize; 3]) -> Self {
        Spare {
            given: Vec::with_capacity(settings),
            cells: Vec::with_capacity(cells),
            rows: Vec::with_capacity(rows),
        }
    }

    /// Hands over the settings and the list as a node takes them.
    pub fn with<'a, R>(
        &mut self,
        settings: impl Iterator<Item = Given<'a, V>>,
        list: &'a [Entry],
        run: impl for<'b> FnOnce(&'b [Given<'b, V>], &'b [Row<'b>]) -> R,
    ) -> R {
        let mut given = empty(std::mem::take(&mut self.given));
        let mut cells = empty(std::mem::take(&mut self.cells));
        let mut rows = empty(std::mem::take(&mut self.rows));
        given.extend(settings);
        cells.extend(list.iter().flat_map(|e| &e.values).map(cell));
        let mut left = &cells[..];
        for entry in list {
            let (values, more) = left.split_at(entry.values.len());
            rows.push(Row {
                id: entry.id,
                values,
            });
            left = more;
        }
        let done = run(&given, &rows);
        self.rows = empty(rows);
        self.cells = empty(cells);
        self.given = empty(given);
        done
    }
}

fn cell(value: &EntryValue) -> Cell<'_> {
    match value {
        EntryValue::Number(x) => Cell::Number(*x),
        EntryValue::Sample(sample) => Cell::Sample(sample.as_deref()),
        EntryValue::Text(text) => Cell::Text(text),
    }
}

/// The same memory, empty, to hold things that last for another time. Collecting what's empty into the same kind of
/// thing keeps its memory. The compiler doesn't promise that, so a test counts what's reserved while playing.
fn empty<A, B>(mut used: Vec<A>) -> Vec<B> {
    used.clear();
    used.into_iter().filter_map(|_| None).collect()
}
