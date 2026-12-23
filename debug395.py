"""#395: says what happens inside for a few of the tries that fail. Puts everything back."""
import os,subprocess
os.chdir('/work/dawai'); P,T='crates/measure/src/hits.rs','crates/measure/tests/hits.rs'
src,tst=open(P).read(),open(T).read(); env={**os.environ,'CARGO_BUILD_JOBS':'3','CARGO_INCREMENTAL':'0'}
def r(s,a,b): assert s.count(a)==1,a; return s.replace(a,b)
s=r(src,"        let Some(begin) = found else {\n",'        eprintln!("  top {top} = {:.1} ms, near {:?}, leaps {}, found {:?}", (top + 1) as f64 * 5.0, (end.saturating_sub(60)) / 2..end / 2, windows.leaps(top, top.saturating_sub(8)..top.saturating_sub(3)), found.map(|b| (b.frame as f64 / 48.0, b.stands_out, b.hz)));\n        let Some(begin) = found else {\n')
s=r(s,"            if louder_before ||",'            eprintln!("  judged {:.1} ms: stands out {:.1}, grows {grows:.1}, leaps {leaps}, louder before {louder_before}", begin.frame as f64 / 48.0, begin.stands_out);\n            if louder_before ||')
s=r(s,"    for top in tops(",'    eprintln!("  jumps from 480 ms: {:.1?}", &windows.jumps()[95..115.min(windows.all.len())]);\n    for top in tops(')
t=tst+'''
#[test]
fn zz_look() {
    for (level, hat_level, ms, shift) in [(0.0, 0.06, 25, 0.0), (0.0, 0.06, 28, 0.0013), (0.01, 0.06, 25, 0.0), (0.06, 0.03, 5, 0.0013), (0.06, 0.03, 15, 0.0031), (0.06, 0.03, 25, 0.0013)] {
        let mut made = Made::new(48_000, 1.0);
        chord(&mut made, -1.0, 3.0, level, 0.005, 4);
        let hat = hiss(6_000.0, 15_000.0, 5);
        let at = 0.5 + shift;
        made.add(at, 0.15, [1.0, 1.0], |t| hat_level * hat(t) * fall(t, 0.05));
        made.add(at + ms as f64 / 1_000.0, 0.4, [1.0, 1.0], kick);
        eprintln!("chord {level}, hat {hat_level} at {:.1} ms, kick {ms} ms later", at * 1e3);
        eprintln!("  => {:?}", made.hits());
    }
}
'''
try:
    open(P,'w').write(s); open(T,'w').write(t)
    x=subprocess.run(['cargo','test','-q','-p','measure','--test','hits','--','zz_look','--nocapture'],env=env,capture_output=True,text=True); print((x.stdout+x.stderr)[-7000:])
finally: open(P,'w').write(src); open(T,'w').write(tst)
