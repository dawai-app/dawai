s=open('/work/plant331.py').read()
i=s.index('F=[\n'); j=s.index(']\nonly=')
new='''F=[
("starts at its level",C,"/ 20.0 * (self.way as f32 - 1.0)","/ 20.0 * (self.way as f32).min(0.0)"),
("silence counts",C,"x.abs() <= SILENT)) {","x.abs() < 0.0)) {"),
("another device doesn't rise",C,"if self.device != Some(device) {","if self.device.is_none() {"),
("any opening rises",V,"    pub fn begun(&self)","    pub fn begun(&self)"),
("takes two seconds",C,"self.way = (self.way + by)","self.way = (self.way + by / 2.0)"),
("dawai asks for no rise",L,"eases: Duration::from_secs(1),","eases: Duration::ZERO,"),
("muted isn't last",C,"if self.out.muted {","if false {"),
("measured before the level",C,"*sides = whole.map(|x| x * level);\\n                self.counts.after_play(begun + n as i64, self.rate, *sides);","self.counts.after_play(begun + n as i64, self.rate, whole);\\n                *sides = whole.map(|x| x * level);"),
("tenths aren't set back",N,"if sample == 0 {","if sample < 0 {"),
("every tenth is the same",N,"sample as u64 * 10 /","sample as u64 /"),
("would is the song",N,"louder(&self.would, done.would)","louder(&self.would, done.song)"),
("not held to full scale",C,"let whole = sides.map(held);","let whole = *sides;"),
("muted in dawai is lost",L,"muted: self.muted,","muted: false,"),
'''
s=s[:i]+"L='crates/dawai/src/launch.rs'\n"+new+s[j:]
s=s.replace("--test speakers\"","--lib --test speakers\"").replace("cargo test -p mac --no-fail-fast","cargo test -p mac --no-fail-fast --lib")
open('/work/plant417b.py','w').write(s)
