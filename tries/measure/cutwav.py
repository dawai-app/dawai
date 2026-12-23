import struct,sys
src,dst,a,b=sys.argv[1],sys.argv[2],float(sys.argv[3]),float(sys.argv[4])
f=open(src,'rb'); h=f.read(4096); i=h.index(b'data')+8; n=int((b-a)*48000)*6
f.seek(i+int(a*48000)*6); d=f.read(n); h=bytearray(h[:i]); struct.pack_into('<I',h,i-4,len(d)); struct.pack_into('<I',h,4,len(h)+len(d)-8)
open(dst,'wb').write(bytes(h)+d)
