import subprocess,re
F='/work/low/crates/measure/src/hits/waves.rs'; was=open(F).read()
faults=[("none","",""),
("1 louder: never asks","louder < LOUDER && steep","steep"),
("2 steep: never asks"," && steep >= AS_STEEP",""),
("3 bands: always","jump < MANY_BANDS\n        && ",""),
("4 goes on: always true","        && goes_on(rate, sound, begin.frame)\n",""),
("5 looks right up to the hit","const UNTIL: usize = 23;","const UNTIL: usize = 3;"),
("6 swells: never",") > STILL_GROWS",") > 99.0"),
("7 sides summed",".zip(lows[i - wave])",".zip(lows[i - wave].map(|x| -x))")]
try:
    for n,a,b in faults:
        assert not a or was.count(a)==1,(n,was.count(a))
        open(F,'w').write(was.replace(a,b) if a else was)
        r=subprocess.run("cargo test --locked -p measure --test hits -- --include-ignored",shell=True,cwd='/work/low',capture_output=True,text=True,timeout=120)
        t=r.stdout+r.stderr
        print(n,'|',re.findall(r'^test (\S+) \.\.\. FAILED',t,re.M) or ('PASSED' if 'test result: ok' in t else t[-600:]),flush=True)
finally: open(F,'w').write(was)
