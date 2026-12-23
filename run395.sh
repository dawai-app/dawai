cd /work/dawai; timeout 200 cargo test -p measure --test hits 2>&1 | grep -v " ok$" | tail -30
python3 - <<'P'
s=open('/work/try/faults.py').read()
s=s.replace("part=sys.argv[1:] and","part=[f for f in F if f[0] in ('no least rise in the close look','swells kept','close hits kept apart')] if sys.argv[1:]==['three'] else sys.argv[1:] and")
open('/work/try/faults3.py','w').write(s)
P
python3 /work/try/faults3.py three; echo DONE
