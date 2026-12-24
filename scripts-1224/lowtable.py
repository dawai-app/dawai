import re,sys
t=open(sys.argv[1] if len(sys.argv)>1 else '/work/trial2.txt').read()
rows=[]
for part in t.split('=== out/')[1:]:
    n=part.split('\n')[0]
    w=[(int(a),int(b)) for a,b in re.findall(r': (\d+) of 30 wrong, (\d+) at most',part)]
    bad=re.findall(r"thread '([^']+)'",part)
    others=[b for b in bad if 'not_hits_in_full' not in b and 'that_touch' not in b]
    print(f"{n:10} table {sum(a for a,_ in w):3} over {sum(max(0,a-b) for a,b in w):2}",
     '|',' '.join(f'{a}' for a,_ in w),'| line',''.join(re.findall(r'(\d+) of 30 lines',part)),
     '| touch',re.findall(r'(?:One|Pair): (\d+) of 140',part),'| mixes',re.findall(r'missed (\d+), extra (\d+)',part),
     '| sums',re.findall(r' sum (\d+)',part),'| FS',re.findall(r'at least (\d+) on the steps, others (\[[^\]]*\]); beats 0-8: (\d+)',part),"| 252",re.findall(r"tries: (\d+)",part),others)
