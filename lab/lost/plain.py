# Which save loses nothing: Windows' file transaction (save.py), or the plain way: new file beside it, a hard link as undo, one POSIX rename over it, then the answer?
# A saver of ours is killed again and again; a second program saves into the same file all the time and looks whether his work is still in what comes after it.
# usage: plain.py tx|plain [kills 240] [bytes 60000] [his: rename|write]      no Studio, about 25 s; run the four side by side
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from save import *
import struct
K.CreateHardLinkW.argtypes=[w.LPCWSTR,w.LPCWSTR,P]; K.SetFileInformationByHandle.argtypes=[w.HANDLE,ctypes.c_int,P,w.DWORD]
def over(new,target):
    "one move, as Rust's std::fs::rename does it: FileRenameInfoEx, replace | POSIX"
    h=K.CreateFileW(new,0x10000,7,None,3,0x80,None)
    if h==BAD: raise ctypes.WinError(ctypes.get_last_error())
    n=('\\??\\'+os.path.abspath(target)).encode('utf-16-le'); b=struct.pack('<IIQI',3,0,0,len(n))+n+b'\0\0'
    ok=K.SetFileInformationByHandle(h,22,b,len(b)); e=ctypes.get_last_error(); K.CloseHandle(h)
    if not ok: raise ctypes.WinError(e)
def stamp(p): s=os.stat(p); return s.st_ino,s.st_size,s.st_mtime_ns
gaps=[]
def plain(target,found,new,job,text):
    "a: beside it. b: the undo is a link, look at IT. c: one move. d: the answer, which lay ready since a"
    side=target+'.kit'+os.path.basename(job)
    with open(side,'wb') as f: f.write(new); f.flush(); os.fsync(f.fileno())
    with open(job+'.next','wb') as f: f.write(text); f.flush(); os.fsync(f.fileno())
    def refuse(): os.remove(job+'.next'); os.remove(side); os.path.exists(job+'.undo') and os.remove(job+'.undo'); raise Refused('changed')
    if not K.CreateHardLinkW(job+'.undo',target,None): e=ctypes.get_last_error(); refuse()
    s=stamp(job+'.undo')
    if sha(open(job+'.undo','rb').read())!=found: refuse()
    g=time.perf_counter()
    if stamp(target)!=s: refuse()                                  # the last look: still the same file, untouched. From here to the move is the gap
    try: over(side,target)
    except OSError: refuse()
    gaps.append((time.perf_counter()-g)*1e6)
    if stamp(job+'.undo')!=s: text=b'HIS WORK LIES IN THE UNDO'; open(job+'.next','wb').write(text)      # he wrote into the old file inside the gap: not lost, but somebody has to say so
    os.rename(job+'.next',job+'.answer')
def restart(d):
    "the only question after a death"
    for x in os.listdir(d):
        if x.endswith('.next'):
            j=f'{d}/{x[:-5]}'; side=f'{d}/target.kit{x[:-5]}'
            if os.path.exists(side): os.remove(j+'.next'); os.remove(side); os.path.exists(j+'.undo') and os.remove(j+'.undo')
            else: os.rename(j+'.next',j+'.answer')
    for x in os.listdir(d):
        if x.startswith('target.kit'): os.remove(f'{d}/{x}')      # died between a and the .next
def text(n,his,size,who='ours'): b=f'{who} {n} his {his} '.encode(); return b+b'x'*(size-len(b)-4)+b'|end'
def parse(b): f=b[:60].split(); return (int(f[1]),int(f[3]),f[0]) if b[-4:]==b'|end' else None
def child(mode,d,size):
    T=f'{d}/target'; n=max([int(x.split('.')[0]) for x in os.listdir(d) if x.endswith('.answer')],default=0); print('go',flush=True); no=0
    while True:
        try: b=open(T,'rb').read(); p=parse(b)
        except OSError: continue
        if not p: continue
        try: (save if mode=='tx' else plain)(T,sha(b),text(n+1,p[1],size),f'{d}/{n+1}'+('.answer' if mode=='tx' else ''),b'OK'); n+=1
        except (Refused,OSError): no+=1
        open(d+'/said','w').write(f'{no} '+' '.join(f'{g:.0f}' for g in gaps[-400:]))
if __name__=='__main__':
    mode=sys.argv[1]
    if len(sys.argv)>5 and sys.argv[5]=='child': child(mode,sys.argv[2],int(sys.argv[3])); sys.exit()
    kills,size,how=int((sys.argv+['240']*2)[2]) if len(sys.argv)>2 else 240,int(sys.argv[3]) if len(sys.argv)>3 else 60000,sys.argv[4] if len(sys.argv)>4 else 'rename'
    c=Counter(); G=[]; t0=time.time()
    with tempfile.TemporaryDirectory(dir='C:/tmp/kit-new/lost',ignore_cleanup_errors=True) as d:
        T=d+'/target'; open(T,'wb').write(text(0,0,size)); m=0; on=True; lost=[]
        def he():
            "blind and busy: takes what lies there, puts his number in, saves; then waits until a version of ours has come after his and looks whether his number is in it"
            global m
            while on:
                try: b=open(T,'rb').read(); p=parse(b)
                except OSError: c['he could not read']+=1; continue
                if not p: c['HE SAW A HALF FILE' if how=='rename' else 'he saw his own half file']+=1; continue
                if p[1]<m: lost.append(m); c['HIS SAVE IS GONE']+=1
                q=text(p[0],m+1,size,'his'); time.sleep(random.uniform(0,.03))
                try:
                    if how=='rename': open(d+'/his','wb').write(q); over(d+'/his',T)
                    else:
                        with open(T,'r+b') as f: f.write(q)
                    m+=1; c['his saves']+=1
                except OSError as e: c[f'his save got an error ({e.winerror or e.errno})']+=1; time.sleep(.001); continue
                e=time.time()+.3
                while on and time.time()<e:
                    try: p2=parse(open(T,'rb').read())
                    except OSError: continue
                    if p2 and p2[2]==b'ours': break
        H=threading.Thread(target=he); H.start(); no=0
        for i in range(kills):
            p=subprocess.Popen([sys.executable,'-I',__file__,mode,d,str(size),'x','child'],stdout=subprocess.PIPE,creationflags=0x08000000); p.stdout.readline(); time.sleep(random.uniform(.005,.1 if size<1e6 else .4)); p.kill(); p.wait()
            if mode=='plain': restart(d)
            s=(open(d+'/said').read().split() if os.path.exists(d+'/said') else []) or ['0']; no+=int(s[0]); G+=map(int,s[1:]); os.path.exists(d+'/said') and os.remove(d+'/said')
            k=max([int(x.split('.')[0]) for x in os.listdir(d) if x.endswith('.answer')],default=0)
            for _ in range(200):
                try: v=parse(open(T,'rb').read())
                except OSError: v=None
                if v: break
            if not v or v[0]>k or v[2]==b'ours' and v[0]!=k: c['FILE AND ANSWER DISAGREE']+=1       # v[0]<k in a file of his: he saved over ours, blind as he is
            if [x for x in os.listdir(d) if '.kit' in x or x.endswith('.next')]: c['LEFTOVER']+=1
        on=False; H.join(); said=sum(open(f'{d}/{x}','rb').read()!=b'OK' for x in os.listdir(d) if x.endswith('.answer')); G.sort()
    print(f'{mode}, {size} bytes, he saves by {how}: {kills} kills in {time.time()-t0:.0f} s; our saves {k}, refused {no}, "his work lies in the undo" {said}',f'| the gap: middle {st.median(G):.0f} us, 99 of 100 under {G[len(G)*99//100]}, longest {G[-1]}' if G else '',dict(c),flush=True)
