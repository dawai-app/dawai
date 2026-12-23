import os,subprocess,sys
os.chdir('/work/dawai'); P,T='crates/measure/src/hits.rs','crates/measure/tests/hits.rs'
src,tst=open(P).read(),open(T).read(); env={**os.environ,'CARGO_BUILD_JOBS':'3','CARGO_INCREMENTAL':'0'}
t=tst+'''
#[test]
fn zz_count() {
    let count = |name: &str, right: usize, make: &(dyn Fn(u32) -> Made + Sync)| {
        let mut off: Vec<(u32, usize)> = std::thread::scope(|scope| { let parts: Vec<_> = (0..3).map(|k| scope.spawn(move || (0..10).map(|n| 3 * n + k).map(|n| (n, make(n).hits().len())).filter(|x| x.1 != right).collect::<Vec<_>>())).collect(); parts.into_iter().flat_map(|p| p.join().unwrap()).collect() }); off.sort();
        eprintln!("{name}: {} of 30 wrong {:?}", off.len(), &off[..off.len().min(8)]);
    };
    let swell = |low: f64, rise: f64| move |n: u32| { let mut m = Made::new(48_000, 1.2); chord_from(low, &mut m, 0.1, 1.1, 0.06, rise, n); m };
    for rise in [0.2, 0.4] { for low in [28.0, 33.0, 45.0, 57.0] { count(&format!("swell over {rise} s from {low}"), 0, &swell(low, rise)); } }
    for low in [28.0, 33.0, 45.0, 57.0] { count(&format!("held from {low}"), 1, &swell(low, 0.005)); }
    let saw = |low: f64, rise: f64| move |n: u32| { let mut m = Made::new(48_000, 1.2); let mut dice = Dice(n); let levels: Vec<f64> = (1..400).map(|n| 1.0 / n as f64).collect(); for out in [-0.07, 0.07] { let (hz, at) = (hz(low + out), dice.roll()); m.add(0.1, 1.1, [1.0, 1.0], |t| 0.2 * (t / rise).min(1.0) * overtones(hz * t + at, &levels[..(9_000.0 / hz) as usize])); } m };
    for low in [28.0, 33.0, 40.0] { count(&format!("a pair of saws swelling from {low}"), 0, &saw(low, 0.4)); }
    for (bpm, from) in [(122.0, 0), (140.0, 0), (170.0, 0)] { let f = mix(48_000, bpm, from + 4).found(); eprintln!("mix at {bpm}: missed {}, extra {}, within 5 ms {}", f.missed.len(), f.extra.len(), f.within(5.0)); }
}
'''
G=("&& after < GROWS * self.all[first]","&& after > 0.0"); A=("self.all[first] > ARRIVES * before &&","self.all[first] > 0.0 * before &&"); N=("        kept.extend(new.filter(alone));\n","        let _ = new.filter(alone);\n")
try:
    open(T,'w').write(t)
    for name,e in [[("as it is",[]),("no second look",[N]),("no limit on growing",[G]),("no limit on louder",[A])][int(i)] for i in sys.argv[1:]]:
        s=src
        for a,b in e: assert s.count(a)==1; s=s.replace(a,b)
        open(P,'w').write(s); x=subprocess.run(['cargo','test','-q','-p','measure','--test','hits','--','zz_count','--nocapture'],env=env,capture_output=True,text=True)
        print('=====',name); print('\n'.join(l for l in (x.stdout+x.stderr).splitlines() if 'wrong' in l and ' 0 of 30' not in l or 'mix at' in l or 'error' in l),flush=True)
finally: open(P,'w').write(src); open(T,'w').write(tst)
