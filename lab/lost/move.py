# Can a save be ONE move? Windows' file transactions (TxF): old file aside, new file in, one word written to the event file, all or nothing.
# usage: move.py [kills, default 400]    no Studio, about 20 s
import ctypes,os,random,subprocess,sys,tempfile,threading,time,hashlib,statistics as st
from collections import Counter
from ctypes import wintypes as w
K=ctypes.WinDLL('kernel32',use_last_error=True); T=ctypes.WinDLL('ktmw32',use_last_error=True)
T.CreateTransaction.restype=K.CreateFileTransactedW.restype=K.CreateFileW.restype=w.HANDLE
T.CreateTransaction.argtypes=[ctypes.c_void_p,ctypes.c_void_p,w.DWORD,w.DWORD,w.DWORD,w.DWORD,w.LPCWSTR]; T.CommitTransaction.argtypes=[w.HANDLE]
K.MoveFileTransactedW.argtypes=[w.LPCWSTR,w.LPCWSTR,ctypes.c_void_p,ctypes.c_void_p,w.DWORD,w.HANDLE]
K.CreateFileTransactedW.argtypes=[w.LPCWSTR,w.DWORD,w.DWORD,ctypes.c_void_p,w.DWORD,w.DWORD,w.HANDLE,w.HANDLE,ctypes.c_void_p,ctypes.c_void_p]
K.CreateFileW.argtypes=[w.LPCWSTR,w.DWORD,w.DWORD,ctypes.c_void_p,w.DWORD,w.DWORD,w.HANDLE]
K.WriteFile.argtypes=[w.HANDLE,ctypes.c_char_p,w.DWORD,ctypes.POINTER(w.DWORD),ctypes.c_void_p]; K.CloseHandle.argtypes=[w.HANDLE]
BAD=w.HANDLE(-1).value
def move(target,new,old,note=None,line=b''):
    "target -> old, new -> target, line at the end of note: all of it or nothing. Gives 0 or Windows' error number"
    t=T.CreateTransaction(None,None,0,0,0,0,None)
    try:
        for a,b in ((target,old),(new,target)):
            if not K.MoveFileTransactedW(a,b,None,None,0,t): return ctypes.get_last_error()
        if note:
            h=K.CreateFileTransactedW(note,4,3,None,4,0x80,None,t,None,None)
            if h==BAD: return ctypes.get_last_error()
            n=w.DWORD(); ok=K.WriteFile(h,line,len(line),ctypes.byref(n),None); K.CloseHandle(h)
            if not ok: return ctypes.get_last_error()
        return 0 if T.CommitTransaction(t) else ctypes.get_last_error()
    finally: K.CloseHandle(t)
def child(d):
    p=lambda x:os.path.join(d,x); print('go',flush=True); n=0
    while True:
        n+=1; open(p('new'),'w').write(f'v{n}'); e=move(p('target'),p('new'),p(f'old{n}'),p('events'),f'v{n}\n'.encode())
        if e: print('error',e,flush=True); return
def one(root,n,out):
    for i in range(n):
        d=os.path.join(root,f'{threading.get_ident()}-{i}'); os.mkdir(d); open(d+'/target','w').write('v0')
        p=subprocess.Popen([sys.executable,'-I',__file__,'child',d],stdout=subprocess.PIPE,text=True,creationflags=0x08000000); p.stdout.readline()
        gone=0; end=time.time()+random.uniform(.005,.06)
        while time.time()<end: gone+=not os.path.exists(d+'/target')
        p.kill(); rest=p.stdout.read().strip(); p.wait(); has=set(os.listdir(d))
        ev=open(d+'/events').read().split() if 'events' in has else []; now=open(d+'/target').read() if 'target' in has else 'GONE'
        olds=sorted(int(x[3:]) for x in has if x[:3]=='old'); right=now==(ev[-1] if ev else 'v0') and olds==list(range(1,len(ev)+1)) and ev==[f'v{k+1}' for k in range(len(ev))]
        out.append(('file, old files and event line agree' if right else f'WRONG now={now} ev={ev[-2:]} olds={olds[-2:]}')+(f' | never missing' if not gone else ' | SEEN MISSING')+(' | '+rest if rest else ''))
if __name__=='__main__':
    if sys.argv[1:2]==['child']: child(sys.argv[2]); sys.exit()
    n=int(sys.argv[1]) if len(sys.argv)>1 else 400; out=[]; t0=time.time()
    with tempfile.TemporaryDirectory(dir='C:/tmp/kit-new/lost') as root:
        T4=[threading.Thread(target=one,args=(root,n//4,out)) for _ in range(4)]; [t.start() for t in T4]; [t.join() for t in T4]
        print(f'{len(out)} kills in {time.time()-t0:.0f} s:'); [print(f'{v:5}  {k}') for k,v in Counter(out).most_common()]
        p=lambda x:os.path.join(root,x)
        for size in (60_000,19_000_000):
            r=[]; f=[]; hs=[]; b=os.urandom(size); open(p('target'),'wb').write(b)
            for i in range(30):
                h=open(p('new'),'wb'); h.write(b); h.flush(); t=time.perf_counter(); os.fsync(h.fileno()); f.append((time.perf_counter()-t)*1e3); h.close()
                t=time.perf_counter(); hashlib.sha1(open(p('target'),'rb').read()).digest(); hs.append((time.perf_counter()-t)*1e3)
                t=time.perf_counter(); e=move(p('target'),p('new'),p(f'o{size}-{i}'),p('events'),b'x\n'); r.append((time.perf_counter()-t)*1e3); assert not e,e
            print(f'{size:>10} bytes: move and line: middle {st.median(r):.1f} ms, slowest {max(r):.1f} | flush of the new file: {st.median(f):.1f}, {max(f):.1f} | read and hash: {st.median(hs):.1f}, {max(hs):.1f}')
        def tr(share,acc,name):
            open(p('t2'),'w').write('his'); open(p('n2'),'w').write('ours'); h=K.CreateFileW(p('t2'),acc,share,None,3,0x80,None); e=move(p('t2'),p('n2'),p('o2')); K.CloseHandle(h)
            print(f'   somebody holds the target ({name}): error {e}, target says {open(p("t2")).read()!r}'); [os.path.exists(p(x)) and os.remove(p(x)) for x in ('t2','n2','o2')]
        tr(3,0x80000000,'reads, shares read+write'); tr(7,0x80000000,'reads, shares all'); tr(1,0x40000000,'writes'); tr(7,0xC0000000,'writes, shares all')
        # inside the open transaction: what do others see, what happens to their save?
        open(p('t3'),'w').write('old'); open(p('n3'),'w').write('ours'); t=T.CreateTransaction(None,None,0,0,0,0,None)
        K.MoveFileTransactedW(p('t3'),p('o3'),None,None,0,t); K.MoveFileTransactedW(p('n3'),p('t3'),None,None,0,t)
        def tryit(name,f):
            try: print(f'   transaction open, {name}:',f())
            except OSError as e: print(f'   transaction open, {name}: refused, {e.winerror or e.errno}')
        tryit('another program reads',lambda:open(p('t3')).read()); tryit('writes in place',lambda:open(p('t3'),'w').write('his'))
        open(p('his'),'w').write('his'); tryit('puts its file over it',lambda:os.replace(p('his'),p('t3')))
        c=T.CommitTransaction(t); print('   commit:',c or ctypes.get_last_error(),'now:',open(p('t3')).read(),'| aside:',open(p('o3')).read()); K.CloseHandle(t)
        # two transactions at one target
        open(p('t4'),'w').write('old'); open(p('n4'),'w').write('A'); open(p('m4'),'w').write('B'); t=T.CreateTransaction(None,None,0,0,0,0,None); K.MoveFileTransactedW(p('t4'),p('o4'),None,None,0,t)
        print('   two hubs at one target: the second gets error',move(p('t4'),p('m4'),p('o5'))); K.CloseHandle(t); print('   first one given up: target says',open(p('t4')).read())
