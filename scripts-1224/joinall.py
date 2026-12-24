import re,sys
def blocks(p,f):
    s=open(p).read()
    s,n=re.subn(r'<<<<<<< [^\n]*\n(.*?)=======\n(.*?)>>>>>>> [^\n]*\n',lambda m:f(m[1],m[2]),s,flags=re.S)
    print(p,n); open(p,'w').write(s)
