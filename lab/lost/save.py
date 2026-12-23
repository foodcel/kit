# The save as ONE move: a Windows file transaction writes over the target, and writes the answer, all of it or nothing.
# usage: save.py [kills, default 400]    no Studio, about 25 s
import ctypes,os,random,subprocess,sys,tempfile,threading,time,hashlib,statistics as st
from collections import Counter
from ctypes import wintypes as w
K=ctypes.WinDLL('kernel32',use_last_error=True); T=ctypes.WinDLL('ktmw32',use_last_error=True); P=ctypes.c_void_p
T.CreateTransaction.restype=K.CreateFileTransactedW.restype=K.CreateFileW.restype=w.HANDLE
T.CreateTransaction.argtypes=[P,P,w.DWORD,w.DWORD,w.DWORD,w.DWORD,w.LPCWSTR]; T.CommitTransaction.argtypes=[w.HANDLE]; K.CloseHandle.argtypes=[w.HANDLE]
K.CreateFileTransactedW.argtypes=[w.LPCWSTR,w.DWORD,w.DWORD,P,w.DWORD,w.DWORD,w.HANDLE,w.HANDLE,P,P]; K.CreateFileW.argtypes=[w.LPCWSTR,w.DWORD,w.DWORD,P,w.DWORD,w.DWORD,w.HANDLE]
K.ReadFile.argtypes=K.WriteFile.argtypes=[w.HANDLE,P,w.DWORD,ctypes.POINTER(w.DWORD),P]; K.GetFileSizeEx.argtypes=[w.HANDLE,ctypes.POINTER(ctypes.c_int64)]
K.SetEndOfFile.argtypes=[w.HANDLE]; K.SetFilePointerEx.argtypes=[w.HANDLE,ctypes.c_int64,P,w.DWORD]
BAD=w.HANDLE(-1).value
class Refused(Exception): pass
def save(target,found,new,answer,text):
    """writes `new` over `target` if that still holds the bytes with the fingerprint `found` (None: it must not exist), and `text` to `answer`.
    No copy of the old bytes: `found` is the fingerprint of the job's own copy, so that copy IS the old file.
    All of it or nothing, also when this program dies. `answer` must not exist yet: whoever answers a job first has answered it. Raises Refused or OSError"""
    t=T.CreateTransaction(None,None,0,0,0,0,None); hs=[]
    def fail(): raise ctypes.WinError(ctypes.get_last_error())
    def file(p,how):
        h=K.CreateFileTransactedW(p,0xC0000000,3,None,how,0x80,None,t,None,None)
        if h==BAD: fail()
        hs.append(h); return h
    def write(h,b):
        n=w.DWORD()
        if not K.WriteFile(h,b,len(b),ctypes.byref(n),None) or n.value!=len(b): fail()
    try:
        write(file(answer,1),text)                                                    # 1: only if it is not there
        h=file(target,1 if found is None else 3)                                      # from here on nobody else can write there
        if found is not None:
            size=ctypes.c_int64(); K.GetFileSizeEx(h,ctypes.byref(size)); old=ctypes.create_string_buffer(size.value); n=w.DWORD()
            if not K.ReadFile(h,old,size.value,ctypes.byref(n),None): fail()
            if hashlib.sha1(old).digest()!=found: raise Refused('somebody else changed the file since this job copied it')
            K.SetFilePointerEx(h,0,None,0)
        write(h,new)
        if not K.SetEndOfFile(h): fail()
        while hs: K.CloseHandle(hs.pop())
        if not T.CommitTransaction(t): fail()
    finally:
        for h in hs: K.CloseHandle(h)
        K.CloseHandle(t)
def body(n,size): return (f'v{n} '.encode()*(size//3))[:size+n%7]+f'|{n}'.encode()
sha=lambda b:hashlib.sha1(b).digest()
def child(d,size):
    p=lambda x:os.path.join(d,x); print('go',flush=True); n=0
    while True:
        n+=1
        try: save(p('target'),sha(body(n-1,size)),body(n,size),p(f'answer{n}'),b'OK')
        except Exception as e: print('error',e,flush=True); return
def one(root,n,out):
    for i in range(n):
        size=random.choice((300,60_000,2_000_000)); d=os.path.join(root,f'{threading.get_ident()}-{i}'); os.mkdir(d); open(d+'/target','wb').write(body(0,size))
        p=subprocess.Popen([sys.executable,'-I',__file__,'child',d,str(size)],stdout=subprocess.PIPE,text=True,creationflags=0x08000000); p.stdout.readline(); half=0; end=time.time()+random.uniform(.005,.09)
        while time.time()<end:
            try: b=open(d+'/target','rb').read(); half+=b!=body(int(b.rsplit(b'|',1)[-1] or -1),size)
            except FileNotFoundError: half+=1
            except (PermissionError,ValueError): pass
        p.kill(); rest=p.stdout.read().strip(); p.wait(); has=set(os.listdir(d)); k=sum(x[:6]=='answer' for x in has)
        right=open(d+'/target','rb').read()==body(k,size) and has=={'target',*(f'answer{j}' for j in range(1,k+1))}
        out.append((f'{size:>8} bytes: file and answer agree' if right else f'WRONG {size} {sorted(has)[-3:]} answers={k} target={open(d+"/target","rb").read()[-6:]}')+(' | a reader saw a half or no file' if half else ' | readers saw only whole files')+(' | '+rest if rest else ''))
if __name__=='__main__':
    if sys.argv[1:2]==['child']: child(sys.argv[2],int(sys.argv[3])); sys.exit()
    n=int(sys.argv[1]) if len(sys.argv)>1 else 400; out=[]; t0=time.time()
    with tempfile.TemporaryDirectory(dir='C:/tmp/kit-new/lost',ignore_cleanup_errors=True) as root:
        X=[threading.Thread(target=one,args=(root,n//4,out)) for _ in range(4)]; [t.start() for t in X]; [t.join() for t in X]
        print(f'{len(out)} kills in {time.time()-t0:.0f} s:'); [print(f'{v:5}  {k}') for k,v in sorted(Counter(out).items())]
        p=lambda x:os.path.join(root,x)
        for size in (60_000,19_000_000):
            r=[]; b=[os.urandom(size),os.urandom(size)]; open(p('target'),'wb').write(b[0])
            for i in range(16): t=time.perf_counter(); save(p('target'),sha(b[i%2]),b[1-i%2],p(f'a{size}-{i}'),b'OK'); r.append((time.perf_counter()-t)*1e3)
            print(f'{size:>10} bytes: the whole save, look with it: middle {st.median(r):.1f} ms, slowest {max(r):.1f}')
            r=[]
            for i in range(16):
                q=p('new'); f=open(q,'wb'); f.write(b[i%2]); f.flush(); os.fsync(f.fileno()); f.close(); t=time.perf_counter(); x=T.CreateTransaction(None,None,0,0,0,0,None); h=K.CreateFileTransactedW(p('target'),0x80000000,1,None,3,0x80,None,x,None,None); K.CloseHandle(h); sha(open(p('target'),'rb').read())
                h=K.CreateFileTransactedW(p(f'm{size}-{i}'),0xC0000000,0,None,1,0x80,None,x,None,None); K.CloseHandle(h); assert K.MoveFileTransactedW(q,p('target'),None,None,1,w.HANDLE(x)),ctypes.get_last_error(); assert T.CommitTransaction(x); K.CloseHandle(w.HANDLE(x)); r.append((time.perf_counter()-t)*1e3)
            print(f'{size:>10} bytes: the same with a move instead of writing (the flush of the new file not counted): middle {st.median(r):.1f} ms, slowest {max(r):.1f}')
        def tr(name,hold,found=b'his'):
            open(p('t2'),'wb').write(b'his'); h=hold and K.CreateFileW(p('t2'),hold[1],hold[0],None,3,0x80,None); a=p(f'a-{name[:9]}')
            try: save(p('t2'),sha(found),b'ours',a,b'OK'); e='saved'
            except (OSError,Refused) as x: e=f'refused: {x}'
            if hold: K.CloseHandle(h)
            print(f'   {name}: {e}; target says {open(p("t2"),"rb").read()}, answer {"there" if os.path.exists(a) else "none"}')
        tr('nobody holds it',None); tr('changed since the copy',None,b'old'); tr('a reader that shares read and write',(3,0x80000000)); tr('b reader that shares all',(7,0x80000000)); tr('c reader that shares only reading',(1,0x80000000)); tr('d writer',(1,0x40000000)); tr('e writer that shares all',(7,0xC0000000))
        open(p('a3'),'w').write('stopped'); open(p('t3'),'w').write('old')
        try: save(p('t3'),sha(b'old'),b'ours',p('a3'),b'OK'); print('   answered already: SAVED ALL THE SAME')
        except OSError as e: print('   answered already:',e,'| target says',open(p('t3')).read())
        os.system(f'mklink /H "{p("link")}" "{p("t3")}" >nul'); save(p('t3'),sha(b'old'),b'ours',p('a4'),b'OK'); print('   a hard link to the target sees:',open(p('link')).read()); save(p('fresh'),None,b'ours',p('a5'),b'OK'); print('   a new file:',open(p('fresh')).read())
