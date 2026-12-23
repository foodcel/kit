# The tool dies while its Studio signs in: that Studio must live on (F24), sign in, and be ended by the next start. Dies the tool later: Windows ends it at once.
# usage: leave.py    about 30 s, 0.6 GB. First with a harmless program instead of Studio; only when that lives on, with a real one, and only with a young login.
import sys,os; sys.path.insert(0,os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from link import *
sys.path.append(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))+'/fit'); import flags
from turn import turn,born
NOTE='C:/tmp/kit-new/lost/studios.txt'
def alive(p): h=K.OpenProcess(0x100000,False,p); r=bool(h) and K.WaitForSingleObject(w.HANDLE(h),0)==0x102; h and K.CloseHandle(h); return r
class Own:
    "a job object per Studio. Its end ends the Studio, but not between the first step of the Studio and its sign-in"
    def __init__(s,note): s.h=K.CreateJobObjectW(None,None); s.note=note; s.kill(True)
    def kill(s,on): e=EL(); e.b.flags=0x200|(0x2000 if on else 0); e.jm=3000*2**20; assert K.SetInformationJobObject(s.h,9,ctypes.byref(e),ctypes.sizeof(e))
    def start(s,x,args,name):
        def before(pid): s.note(f'{pid} {born(pid)}'); s.kill(False)          # it stands still yet: first the note, then Windows lets go of it
        s.pid=raw.launch(x,args,name,s.h,before).pid; s.kill(True); return s.pid
def noted(file):
    "the Studios in the notes that still live: number and birth time, a number alone is no identity (F145)"
    return [(int(r[0]),int(r[1])) for r in map(str.split,open(file)) if r[0].isdigit() and born(int(r[0]))==int(r[1])] if os.path.exists(file) else []
def leftovers(file):
    "the next start of the tool ends what the last one left behind: under the start lock, and only when nobody signs in any more"
    rows=noted(file); n=[]
    if not rows: return n
    if K.WaitForSingleObject(raw.ONE,180000) not in (0,0x80): raise TimeoutError
    try:
        raw.quiet(90)
        for p,b in rows:
            if born(p)==b: h=K.OpenProcess(0x101001,False,p); K.TerminateProcess(w.HANDLE(h),1); K.WaitForSingleObject(w.HANDLE(h),20000); K.CloseHandle(h); n.append(p)
        return n
    finally: K.ReleaseMutex(raw.ONE)
if __name__=='__main__':
    if sys.argv[1:2]==['child']:
        x=sys.executable if sys.argv[2]=='stub' else flags.exe('fps60+nopack'); o=Own(lambda t:open(NOTE,'a').write(t+'\n')); print('go',flush=True); o.start(x,['-I','-c','import time;time.sleep(60)'] if sys.argv[2]=='stub' else ['--headless'],'lost-leave'); print('signed in',flush=True); time.sleep(60); sys.exit()
    T=time.time(); say=lambda *a:print(f'{time.time()-T:6.2f}s',*a,flush=True)
    def try_(what,when):
        open(NOTE,'w').close(); p=subprocess.Popen([sys.executable,'-I','-X','utf8',__file__,'child',what],stdout=subprocess.PIPE,text=True,creationflags=0x08000000); p.stdout.readline()
        while not (r:=open(NOTE).read().split()): time.sleep(.01)
        pid=int(r[0]); t=time.time()
        if when=='late': p.stdout.readline()
        else: time.sleep(when)
        busy=len(raw.signing_in()); p.kill(); p.wait(); time.sleep(.3); a=alive(pid); say(f'{what}: tool killed {time.time()-t-.3:.1f} s after the start ({busy} signing in); its Studio lives on: {a}'); return pid,a
    with turn(gb=1,minutes=2,who='lost leave'):
        pid,a=try_('stub',.8); assert a,'dies with the tool: no try with a Studio'; say('   next start ends',leftovers(NOTE),'| alive:',alive(pid))
        pid,a=try_('stub','late'); assert not a,'outlives the tool although signed in'
        age=login_age(); say('login age',age and round(age,1),'min')
        if age is None or age>12: sys.exit('the login is old: a start now renews it, no kill near that')
        pid,a=try_('studio',.7); t=time.time(); say('   next start ends',leftovers(NOTE),f'after {time.time()-t:.1f} s | alive:',alive(pid))
        pid,a=try_('studio','late'); say('   (must be False)'); say('left to end:',leftovers(NOTE))
