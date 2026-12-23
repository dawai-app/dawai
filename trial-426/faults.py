import subprocess
D='/work/dawai/app/'
F=[
('link/shown.ts',"n.in === heard[i - 1]!.id","false"),
('link/shown.ts',"x = heard.find((y) => y.id === x!.in)","x = undefined"),
('link/shown.ts',"add(held.naming(n.id, \"node\").filter((x) => x.in === n.id), box ?? n.id)","add(held.naming(n.id, \"node\").filter((x) => x.in === n.id), n.id)"),
('link/shown.ts',"boxes.length > 1 && boxes","boxes.length > 0 && boxes"),
('link/shown.ts',"boxes.includes(n) && ",""),
('link/shown.ts',"!isNamed(n, info(n)) && ",""),
('link/shown.ts',"a.node - b.node || a.setting - b.setting","b.node - a.node"),
('link/shown.ts',"|| a.setting - b.setting",""),
('link/shown.ts',"listens < 0 ? undefined : listens","undefined"),
('link/shown.ts',"return box ? this.#trackOf(box) : at","return at"),
('link/shown.ts',"holds && !boxOf.has(n.id)","holds"),
('link/shown.ts',"number(a.id) - number(b.id)","number(b.id) - number(a.id)"),
('link/shown.ts',"x?.toLowerCase() === nameOf(n, info).toLowerCase()","x === nameOf(n, info)"),
('views/model.ts',"n.holds && !n.inside).length < 2","n.holds).length < 2"),
('views/model.ts',"length < 2) return all","length < 1) return all"),
('link/act.ts',"t?.name ?? (n &&","(n &&"),
('link/act.ts',"called ?? `${named(id)} ${s.name}`","called ?? `${node.name} ${s.name}`"),
]
for f,a,b in F:
    s=open(D+f).read(); assert s.count(a)==1,(a,s.count(a))
    open(D+f,'w').write(s.replace(a,b))
    t=subprocess.run("node --test 'link/*.test.ts'",shell=True,cwd=D,capture_output=True).returncode
    z=subprocess.run("node link/zz_trial.ts 500",shell=True,cwd=D,capture_output=True).returncode
    open(D+f,'w').write(s)
    print('tests','noticed' if t else 'MISSED ','| trial','noticed' if z else 'missed ','|',a[:60],'->',b[:40])
