# What lies on the disk when a program is killed in the middle of ReplaceFileW? A child swaps two small files as fast as it can, we end it at a random moment and look. No Studio.
# usage: replace_kill.py [kills, default 400]      4 children at a time, about 20 s
import ctypes,os,random,subprocess,sys,tempfile,threading,time
from collections import Counter
K=ctypes.WinDLL('kernel32',use_last_error=True); K.ReplaceFileW.argtypes=[ctypes.c_wchar_p]*3+[ctypes.c_uint32,ctypes.c_void_p,ctypes.c_void_p]
def child(d):
    t,a,b=(os.path.join(d,x) for x in ('target','a','b')); print('go',flush=True)
    while True:
        if not K.ReplaceFileW(t,a,b,0,None,None): print('error',ctypes.get_last_error(),flush=True); return
        a,b=b,a                                   # what was pushed aside is the next new file
def one(root,n,out):
    for i in range(n):
        d=os.path.join(root,f'{threading.get_ident()}-{i}'); os.mkdir(d)
        for x in ('target','a'): open(os.path.join(d,x),'w').write(x)
        p=subprocess.Popen([sys.executable,'-I',__file__,'child',d],stdout=subprocess.PIPE,text=True,creationflags=0x08000000); p.stdout.readline()
        time.sleep(random.uniform(.002,.03)); p.kill(); rest=p.stdout.read().strip(); p.wait(); out.append(' + '.join(sorted(os.listdir(d)))+(' | '+rest if rest else ''))
if __name__=='__main__':
    if sys.argv[1:2]==['child']: child(sys.argv[2]); sys.exit()
    n=int(sys.argv[1]) if len(sys.argv)>1 else 400; out=[]; t0=time.time()
    with tempfile.TemporaryDirectory() as root:
        T=[threading.Thread(target=one,args=(root,n//4,out)) for _ in range(4)]; [t.start() for t in T]; [t.join() for t in T]
    print(f'{len(out)} kills in {time.time()-t0:.0f} s. What was there afterwards:')
    for k,v in Counter(out).most_common(): print(f'{v:5}  {k}   {"<- THE TARGET IS GONE" if "target" not in k else ""}')
