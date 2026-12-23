# A copy of a place from which Studio can make no texture packs on the owner's account: every SurfaceAppearance and MaterialVariant becomes another,
# empty class, before Studio ever sees the file. No Studio, 0.3 s for 19 MB. usage: nopbr.py in.rbxl out.rbxl
# shortcut: reads lz4 and plain chunks only, not the zstd ones Studio itself saves (Python 3.13 has none); place.rs has to read both.
import sys,struct
PBR=(b'SurfaceAppearance',b'MaterialVariant'); SPARE=(b'Configuration',b'Actor',b'WorldModel',b'Folder')
def lz4(b):
    o=bytearray(); i=0
    def more(l):
        nonlocal i
        while l>=15:
            x=b[i]; i+=1; l+=x
            if x<255: break
        return l
    while i<len(b):
        t=b[i]; i+=1; l=more(t>>4); o+=b[i:i+l]; i+=l
        if i>=len(b): break
        d=b[i]|b[i+1]<<8; i+=2; m=more(t&15)+4; s=len(o)-d
        if d>=m: o+=o[s:s+m]
        else:
            for k in range(m): o.append(o[s+k])
    return bytes(o)
def chunks(b):
    i=32
    while i<len(b):
        n=b[i:i+4]; c,u=struct.unpack_from('<II',b,i+4); e=i+16+(c or u); yield n,c,b[i:e],b[i+16:e]; i=e
def plain(c,r):
    if r[:4]==b'\x28\xb5\x2f\xfd' and c: raise ValueError('a place saved by Studio (zstd): this program can not look into it, so it must not be opened')
    return lz4(r) if c else r
def name(d): n=struct.unpack_from('<I',d,4)[0]; return d[8:8+n],8+n
def classes(b):
    "{class number: (name, how many)}"
    r={}
    for n,c,_,x in chunks(b):
        if n==b'INST': d=plain(c,x); k,p=name(d); r[struct.unpack_from('<I',d)[0]]=(k,struct.unpack_from('<I',d,p+1)[0])
    return r
def pbr(b): return sum(m for k,m in classes(b).values() if k in PBR)
def clean(b):
    have=classes(b); bad={i for i,(k,_) in have.items() if k in PBR}; spare=[k for k in SPARE if k not in {k for k,_ in have.values()}]; out=[b[:32]]
    for n,c,whole,x in chunks(b):
        if n in (b'INST',b'PROP') and bad:
            d=plain(c,x) if n==b'INST' or struct.unpack_from('<I',plain(c,x))[0] in bad else b''
            if d and struct.unpack_from('<I',d)[0] in bad:
                k,p=name(d)
                if n==b'PROP' and k!=b'Name': continue
                if n==b'INST': new=spare[0]; d=d[:4]+struct.pack('<I',len(new))+new+d[p:]
                whole=n+struct.pack('<III',0,len(d),0)+d
        out.append(whole)
    r=b''.join(out); assert pbr(r)==0 and sum(m for _,m in classes(r).values())==sum(m for _,m in have.values()); return r
if __name__=='__main__':
    b=open(sys.argv[1],'rb').read(); r=clean(b); open(sys.argv[2],'wb').write(r); print(f'{pbr(b)} PBR instances before, {pbr(r)} now; {sum(m for _,m in classes(r).values())} instances in both; {len(b)} -> {len(r)} bytes')
