import subprocess,os,re,sys
os.chdir('/work/dawai'); p='crates/measure/src/hits.rs'; src=open(p).read()
env={**os.environ,'CARGO_BUILD_JOBS':'3','CARGO_INCREMENTAL':'0'}
F=[("nothing planted",[]),
("places 10 ms late",[("        frame: begin.frame,\n        strength","        frame: begin.frame + rate as usize / 100,\n        strength")]),
("the right side ignored",[("*value = sample.map(usable);","*value = [usable(sample[0]), 0.0];"),("sum += sides[0] + sides[1];","sum += sides[0];")]),
("the left side ignored in the close look",[("sum += sides[0] + sides[1];","sum += sides[1];")]),
("no lower limit",[("const LEAST_RISE: f64 = 5.0;","const LEAST_RISE: f64 = -99.0;"),("&& jump >= clear","")]),
("no least rise in the close look",[("const LEAST_RISE: f64 = 5.0;","const LEAST_RISE: f64 = -99.0;")]),
("clear ignored",[("&& jump >= clear","")]),
("swells kept",[("if louder_before ||","if true ||")]),
("only the steepest rise",[("const NEARLY: f64 = 0.7;","const NEARLY: f64 = 1.0;")]),
("close hits kept apart",[("const APART_MS: u64 = 30;","const APART_MS: u64 = 1;")]),
("the start always taken for silence",[("energy(4) > 0.08 * energy(40)","false && energy(4) > 0.08 * energy(40)")]),
("the sides added up",[("*value = sample.map(usable);","*value = [usable(sample[0]) + usable(sample[1]); 2];")]),
("cuts 1 ms late",[("const CUT_BEFORE_MS: u64 = 2;","const CUT_BEFORE_MS: u64 = 1;")]),
("cuts may pass the hit in front",[(".max(least)","")]),
("no second look with the lows",[("        kept.extend(new.filter(alone));\n","        let _ = new.filter(alone);\n")]),
("the second look keeps what goes on growing",[("&& after < GROWS * self.all[first]","&& after > 0.0")]),
("the second look keeps what isn't much louder",[("self.all[first] > ARRIVES * before &&","self.all[first] > 0.0 * before &&")]),
("the second look doubles hits",[("kept.iter().all(|k| k.frame.abs_diff(begin.frame) >= close)","kept.iter().all(|k| k.frame.abs_diff(begin.frame) >= 1)")]),
("only the lower of the two looks",[("[f64; 2] = [800.0, 5_000.0]","[f64; 2] = [800.0, 800.0]")]),
]
part=[f for f in F if f[0] in ('the second look keeps what goes on growing',"the second look keeps what isn't much louder")] if sys.argv[1:]==['three'] else sys.argv[1:] and [F[i] for i in range(*map(int,sys.argv[1:3]))] or F
try:
  for name,edits in part:
    s=src
    for a,b in edits:
      if s.count(a)!=1: print('NOT PLANTED',name,s.count(a),a); break
      s=s.replace(a,b)
    else:
      open(p,'w').write(s)
      r=subprocess.run(['cargo','test','-q','-p','measure','--test','hits'],env=env,capture_output=True,text=True)
      o=r.stdout+r.stderr; bad=sorted(set(re.findall(r"^    (\w+)$",o,re.M)))
      print(name,'->',('BUILD FAILED '+o[-600:]) if 'could not compile' in o else (bad or 'NOTHING NOTICED'),flush=True)
finally: open(p,'w').write(src)
