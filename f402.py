ROOT='/work/slice'; FILE='crates/translator/src/recordings.rs'; TEST=['-p','translator','--test','heard','--test','values']
F=[('nothing planted',[]),
('it runs on but doesn\'t fade',[('                    fade_out(&mut part, self.fades);\n','')]),
('it fades but doesn\'t run on',[('to: place(runs_on),','to: place(ends),')]),
('it runs on past the recording\'s end',[('ends.saturating_add(fades as i64).min(frames)','ends.saturating_add(fades as i64)')]),
('the fade isn\'t compared',[('let part = (cut.from, cut.to, cut.fades);','let part = (cut.from, cut.to, 0);')]),
('1 ms is counted at 48,000 for any recording',[('(of.rate / 1000.0).round() as usize','48usize')]),
('its beats grow with it',[('(ends - starts) as f64 / frames as f64','(ends + 48 - starts) as f64 / frames as f64')]),
('a whole recording fades too',[('            fades: 0,','            fades: 48,')]),
('it fades over 2 ms',[('(of.rate / 1000.0).round() as usize','(of.rate / 500.0).round() as usize')]),
]
