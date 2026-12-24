"""A bell's traits: bell.py <one held note.wav> ... It looks at the first 7.8 s. "off" is a tone more than 3 % from every whole multiple of the lowest."""
import sys; sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__))); sys.dont_write_bytecode=True
from traits import *
for p in sys.argv[1:]:
    l,r=[s[:int(7.8*RATE)] for s in sides(p)]; L=loudness(l,r); t=max(range(len(L)),key=L.__getitem__)
    print(p,"top at",t*10,"ms",round(L[t],1),"fallen 20 dB after",next((i-t)/100 for i in range(t,len(L)) if max(L[i:i+10])<L[t]-20))
    n=32768; w=spectrum(l[960:960+n],r[960:960+n],n); mx=max(w)
    pk=[(k*RATE/n,db(w[k]/mx)) for k in range(4,n//2-4) if w[k]==max(w[k-4:k+5]) and db(w[k]/mx)>-30]
    lo=pk[0][0]; print([(round(h),round(d,1),round(h/lo,2),"off" if abs(h-round(h/lo)*lo)/(round(h/lo)*lo)>.03 else "") for h,d in pk])
    for at in (0,.25,.5,1,1.5,2,3,4):
        i=int(at*RATE); s=spectrum(l[i:i+8192],r[i:i+8192],8192); lv=db(sum(v*v for q in(l[i:i+8192],r[i:i+8192]) for v in q)/16384)
        print(at,"whole %.1f above 1k %.1f"%(lv,lv+db(share(s,8192,1000,24000))))
