"""How loud a song is, in LUFS: lufs.py <sound.wav>[@from-to] ... Checked on 24 December 2026 against dawai's own `hear`: within 0.2 dB."""
import sys; sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__))); sys.dont_write_bytecode=True
from traits import *
def k(x):
    for b0,b1,b2,a1,a2 in ((1.53512485958697,-2.69169618940638,1.19839281085285,-1.69065929318241,0.73248077421585),(1,-2,1,-1.99004745483398,0.99007225036621)):
        y=[];p=q=u=v=0.
        for s in x:
            o=b0*s+b1*p+b2*q-a1*u-a2*v; q=p;p=s;v=u;u=o; y.append(o)
        x=y
    return x
for p in sys.argv[1:]:
    p,_,t=p.partition("@"); a,b=map(float,(t or "0-32").split("-"))
    l,r=[k(s[int(a*RATE):int(b*RATE)]) for s in sides(p)]
    n=19200;h=4800; e=[l[i]**2+r[i]**2 for i in range(len(l))]
    c=[sum(e[i:i+h])/h for i in range(0,len(e)-h+1,h)]
    bl=[sum(c[i:i+4])/4 for i in range(len(c)-3)]
    L=lambda z:-0.691+10*math.log10(z+1e-12)
    g=[z for z in bl if L(z)>-70]
    if not g: print(p,t,"silent"); continue
    m=L(sum(g)/len(g))-10
    g=[z for z in g if L(z)>m]; print(p,t,"LUFS %.1f"%L(sum(g)/len(g)))
