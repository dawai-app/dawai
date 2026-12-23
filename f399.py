ROOT='/work/sound-rows'; FILE='crates/kit/src/sound/clip.rs'; TEST=['-p','kit','--test','clip']
F=[('nothing planted',[]),
('soft is the curve alone',[('    share(within + past, a, b, there)\n','    share((within + past) * 0.0 + there * (b - a), a, b, there)\n')]),
('nothing past the top',[('    share(within + past, a, b, in_b)','    share(within + past * 0.0, a, b, in_b)')]),
('soft is too steep',[('(aa + bb) * 2.5','(aa + bb) * 2.4')]),
('no highs put back',[('let new = self.bright[side].next(x);','let new = x + self.bright[side].next(x) * 0.0;')]),
('it can pass the top',[('curve(old, new).max(-1.0).min(1.0)','curve(old, new) * 1.0001')]),
('sides share what was last',[('replace(&mut self.last[side], new)','replace(&mut self.last[side.min(0)], new)')]),
('fold near nothing is wrong',[('1.0 - half * half * (1.0 / 6.0)','1.0 - half * half * (1.0 / 2.0)')]),
('clear forgets half',[('        self.last.iter_mut().for_each(|side| side.clear(which));\n','')]),
('the same sample twice',[('same.pick(there, sum','same.pick(there * 0.0, sum')]),
]
