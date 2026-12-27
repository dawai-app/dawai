use song::{Hold, Value, Written};

/// One setting of a tool, as data.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub id: &'static str,
    pub name: &'static str,
    pub help: &'static str,
    /// A number, a choice or a switch.
    pub holds: Hold,
    pub start: Value,
    /// Such as `%` or `st`. Nothing for a choice, a switch or a plain number.
    pub unit: &'static str,
    /// Whether the window fills it in from its Grid menu, so that a panel needn't ask.
    pub is_the_grid: bool,
}

impl Setting {
    /// As one of `song`'s, which reads and writes values in the same words as a node's settings.
    pub fn of_song(&self) -> song::Setting {
        let unit = self.unit;
        // What can go either way says which: `+12 st`.
        let has_a_sign = match self.holds {
            Hold::Whole { low, .. } => low < 0,
            Hold::Number { low, .. } => low < 0.0,
            _ => false,
        };
        let write = move |x: f64| {
            let sign = if has_a_sign && x > 0.0 { "+" } else { "" };
            format!("{sign}{x} {unit}").trim_end().to_string()
        };
        let read = move |text: &str| {
            let text = text.replace('\u{a0}', " ").replace('−', "-").to_lowercase();
            let text = text.trim();
            let number = text.strip_suffix(&unit.to_lowercase()).unwrap_or(text);
            let x: f64 = number.trim_end().parse().ok()?;
            x.is_finite().then_some(x)
        };
        song::Setting {
            id: self.id,
            shown: Some(self.name),
            holds: self.holds,
            scale: song::Scale::default(), // nothing glides between two values of a tool
            start: Some(self.start.clone()),
            unit,
            fast: false,
            amount: None,
            written: Written::new(write).and_read(read),
            amount_written: Written::default(),
        }
    }

    /// A value in words that read back as the same: `+12 st`, `on`.
    pub fn written(&self, value: &Value) -> String {
        match value {
            Value::Switch(on) => if *on { "on" } else { "off" }.into(),
            Value::Whole(n) => self.of_song().written.write(*n as f64),
            Value::Number(x) => self.of_song().written.write(*x),
            Value::Text(text) => text.to_string(),
            other => other.to_string(),
        }
    }

    /// What it can be: `-48 st to +48 st`, `Low, Band or High`.
    pub fn range(&self) -> String {
        let between = |low: Value, high: Value| {
            let [low, high] = [low, high].map(|end| self.written(&end));
            format!("{low} to {high}")
        };
        match self.holds {
            Hold::Whole { low, high } => between(low.into(), high.into()),
            Hold::Number { low, high } => between(low.into(), high.into()),
            Hold::Choice([most @ .., last]) if !most.is_empty() => {
                format!("{} or {last}", most.join(", "))
            }
            Hold::Choice(all) => all.concat(),
            _ => "on or off".into(),
        }
    }

    /// Whether it can hold this. If not, what it can.
    pub(crate) fn takes(&self, value: &Value) -> Result<(), String> {
        let fits = match (self.holds, value) {
            (Hold::Whole { low, high }, Value::Whole(n)) => (low..=high).contains(n),
            (Hold::Number { low, high }, Value::Number(x)) => (low..=high).contains(x),
            (Hold::Choice(all), Value::Text(one)) => all.contains(&&**one),
            (Hold::Switch, Value::Switch(_)) => true,
            _ => false,
        };
        if fits {
            return Ok(());
        }
        // Nothing can be read from no words, so this says what can.
        let can = self.of_song().read("");
        Err(can.err().unwrap_or_else(|| "It can't be that".into()))
    }
}
