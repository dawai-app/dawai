import sys,math,array
def load(p):
    b=open(p,"rb").read(); i=b.index(b"data")+8; b=b[i:]; n=len(b)//6
    g=lambda o:[int.from_bytes(b[k+o:k+o+3],"little",signed=True)/8388608 for k in range(0,n*6,6)]
    return g(0),g(3)
def bq(x,b0,b1,b2,a1,a2):
    o=array.array('d',bytes(8*len(x))); x1=x2=y1=y2=0.
    for i,v in enumerate(x):
        y=b0*v+b1*x1+b2*x2-a1*y1-a2*y2; x2=x1;x1=v;y2=y1;y1=y;o[i]=y
    return o
def hp(x,f,q):
    w=2*math.pi*f/48000;c=math.cos(w);a=math.sin(w)/2/q;n=1+a; return bq(x,(1+c)/2/n,-(1+c)/n,(1+c)/2/n,-2*c/n,(1-a)/n)
db=lambda p:10*math.log10(p+1e-20)
for p in sys.argv[1:]:
    l,r=load(p); n=len(l); pk=max(max(map(abs,l)),max(map(abs,r)))
    k=[bq(bq(x,1.53512485958697,-2.69169618940638,1.19839281085285,-1.69065929318241,.73248077421585),1,-2,1,-1.99004745483398,.99007225036621) for x in (l,r)]
    bl=[]
    for s in range(0,n-19200+1,4800): bl.append(sum(v*v for x in k for v in x[s:s+19200])/19200)
    g=[b for b in bl if db(b)-.691>-70]; t=db(sum(g)/len(g))-.691-10; g=[b for b in g if db(b)-.691>t]
    print(p.split("/")[-1],f"{n/48000:.2f} s, peak {20*math.log10(pk):.1f} dB, loudness {db(sum(g)/len(g))-.691:.1f} LUFS")
    h=hp(hp(l,3000,.541),3000,1.307); w=48; e=[max(map(abs,h[i:i+w])) for i in range(0,n-w,w)]
    top=sorted(range(len(e)),key=lambda i:-e[i])[:8]
    print("  above 3 kHz, loudest milliseconds:",", ".join(f"{i/1000:.3f} s {20*math.log10(e[i]+1e-9):.0f} dB" for i in sorted(top)))
    s=[abs(l[i+1]-l[i]) for i in range(n-1)]; m=max(range(n-1),key=lambda i:s[i]); print(f"  largest step from one sample to the next: {s[m]:.4f} at {m/48000:.3f} s; first sample {l[0]:.6f}, last 10 ms {20*math.log10(max(map(abs,l[-480:]))+1e-9):.0f} dB")
