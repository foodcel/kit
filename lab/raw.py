# Starts one Studio by hand: on a desktop nobody sees, without the right to hold the mouse (F169), in a job object with a memory limit.
# One start at a time on the whole PC, and only when every young Studio, the owner's too, has signed in (F20 to F22). Ends with this script.
import ctypes,sys,os,time,shutil,glob,re,subprocess
HERE=os.path.dirname(os.path.abspath(__file__)).replace('\\','/')+'/'; OUT='C:/tmp/kit-final/lab/rs/'
from ctypes import wintypes as w
sys.path.insert(0,HERE)
from lab import K,PS,PMC,FT,Sampler,cpu,free
U=ctypes.WinDLL('user32',use_last_error=True)
class SI(ctypes.Structure): _fields_=[('cb',w.DWORD),('r',w.LPWSTR),('desk',w.LPWSTR),('title',w.LPWSTR)]+[(n,w.DWORD) for n in('x','y','xs','ys','xc','yc','fill','flags')]+[('show',w.WORD),('cb2',w.WORD),('r2',ctypes.c_void_p),('i',w.HANDLE),('o',w.HANDLE),('e',w.HANDLE)]
class PI(ctypes.Structure): _fields_=[('p',w.HANDLE),('t',w.HANDLE),('pid',w.DWORD),('tid',w.DWORD)]
class BL(ctypes.Structure): _fields_=[('a',ctypes.c_int64),('b',ctypes.c_int64),('flags',w.DWORD),('mn',ctypes.c_size_t),('mx',ctypes.c_size_t),('n',w.DWORD),('af',ctypes.c_size_t),('pr',w.DWORD),('sc',w.DWORD)]
class EL(ctypes.Structure): _fields_=[('b',BL),('io',ctypes.c_uint64*6),('pm',ctypes.c_size_t),('jm',ctypes.c_size_t),('pp',ctypes.c_size_t),('pj',ctypes.c_size_t)]
class SA(ctypes.Structure): _fields_=[('n',w.DWORD),('d',ctypes.c_void_p),('i',w.BOOL)]
K.CreateJobObjectW.restype=K.CreateFileW.restype=U.CreateDesktopW.restype=U.GetProcessWindowStation.restype=K.GetCurrentProcess.restype=K.CreateMutexW.restype=w.HANDLE
K.DuplicateHandle.argtypes=[w.HANDLE,w.HANDLE,w.HANDLE,ctypes.POINTER(w.HANDLE),w.DWORD,w.BOOL,w.DWORD]; K.ReleaseMutex.argtypes=[w.HANDLE]
K.CreateFileW.argtypes=[w.LPCWSTR,w.DWORD,w.DWORD,ctypes.c_void_p,w.DWORD,w.DWORD,w.HANDLE]
K.AssignProcessToJobObject.argtypes=[w.HANDLE,w.HANDLE]; K.ResumeThread.argtypes=[w.HANDLE]; K.WaitForSingleObject.argtypes=[w.HANDLE,w.DWORD]; K.GetExitCodeProcess.argtypes=[w.HANDLE,ctypes.POINTER(w.DWORD)]; K.TerminateJobObject.argtypes=[w.HANDLE,w.UINT]; K.SetInformationJobObject.argtypes=[w.HANDLE,ctypes.c_int,ctypes.c_void_p,w.DWORD]
LOGS=os.path.expandvars(r'%LOCALAPPDATA%\Roblox\logs')
def login_age():
    best=None
    for f in sorted(glob.glob(LOGS+r'\*.log'),key=os.path.getmtime,reverse=True)[:25]:
        try: b=open(f,'rb').read(262144)
        except OSError: continue
        if b'AuthTokenRefresh, Retrieved new access token' in b:
            a=(time.time()-os.path.getctime(f))/60; best=a if best is None else min(best,a)
    return best
def exe():
    o=subprocess.run(['powershell','-NoProfile','-Command',r"Get-ChildItem $env:LOCALAPPDATA\Roblox\Versions\*\RobloxStudioBeta.exe | % { $_.VersionInfo.ProductVersion + '|' + $_.FullName }"],capture_output=True,text=True).stdout
    rows=[l.split('|') for l in o.split('\n') if '|' in l]; rows.sort(key=lambda r:[int(x) for x in re.findall(r'\d+',r[0])]); return rows[-1]
DESK=U.CreateDesktopW('kflab',None,None,0,0x10000000,None)      # lives as long as this handle (F168)
ONE=K.CreateMutexW(None,False,'Local\\kit-lab-one-start')         # Windows gives it back when its holder dies
def signing_in():
    "Studio logs of the last 3 minutes without the sign-in line whose Studio still lives (it holds its log open for writing)"
    r=[]
    for f in glob.glob(LOGS+r'\*Studio*.log'):
        try:
            if time.time()-os.path.getctime(f)>180 or b'Login ready to enter User scope' in open(f,'rb').read(2**21): continue
        except OSError: continue
        h=K.CreateFileW(f,0x80000000,1,None,3,0x80,None)      # asks for a file that nobody else writes: refused at once while a Studio has it
        if h==w.HANDLE(-1).value: r.append(f)
        else: K.CloseHandle(h)
    return r
def quiet(limit):
    t=time.time()
    while signing_in():
        if time.time()-t>limit: raise TimeoutError(f'a Studio has been signing in for {limit} s: no start now, it could sign the whole PC out')
        time.sleep(.1)
def launch(x,args,name,job,before=None):
    "starts x in the job object; comes back when it has signed in or ended; a sign-in that hangs is an error, never a start on top of it"
    d=OUT+name; os.makedirs(d,exist_ok=True); sa=SA(ctypes.sizeof(SA),None,True)
    if K.WaitForSingleObject(ONE,180000) not in (0,0x80): raise TimeoutError('another start holds the lock since 3 minutes')
    try:
        quiet(90)
        h=K.CreateFileW(d+'/studio.txt',0x40000000,3,ctypes.byref(sa),2,0x80,None); me=K.GetCurrentProcess(); st=w.HANDLE()
        # all rights to our window station but WINSTA_WRITEATTRIBUTES; the child takes this copy because its desktop name has no station in it
        if not K.DuplicateHandle(me,U.GetProcessWindowStation(),me,ctypes.byref(st),0xF0000|0x37F&~0x10,True,0): raise ctypes.WinError(ctypes.get_last_error())
        si=SI(); si.cb=ctypes.sizeof(si); si.desk='kflab'; si.flags=0x100; si.o=si.e=h; pi=PI(); t=time.time()
        ok=K.CreateProcessW(x,ctypes.create_unicode_buffer(subprocess.list2cmdline([x]+args)),None,None,True,0x4|0x08000000,None,d,ctypes.byref(si),ctypes.byref(pi)); e=ctypes.get_last_error()
        K.CloseHandle(h); K.CloseHandle(st)
        if not ok: raise ctypes.WinError(e)
        K.AssignProcessToJobObject(job,pi.p)
        if before: before(pi.pid)
        K.ResumeThread(pi.t)
        if K.WaitForSingleObject(pi.p,1500)==0x102: quiet(90)      # its log is there after about half a second
        return pi
    finally: K.ReleaseMutex(ONE)
def run(name,args,limit=60,cap_mb=2600,quiet=False):
    ver,x=exe(); d=OUT+name; so=d+'/studio.txt'; box=[]
    job=K.CreateJobObjectW(None,None); e=EL(); e.b.flags=0x2000|0x200; e.jm=cap_mb*2**20; K.SetInformationJobObject(job,9,ctypes.byref(e),ctypes.sizeof(e))
    t=time.time(); pi=launch(x,args,name,job,lambda pid:box.append(Sampler(pid))); S=box[0]
    r=K.WaitForSingleObject(pi.p,int(limit*1000)); sec=time.time()-t; c=cpu(S)
    code=w.DWORD(); K.GetExitCodeProcess(pi.p,ctypes.byref(code))
    print(f'[{name}] v{ver} '+('ended by itself' if r==0 else f'STILL RUNNING after {limit} s, ended by me')+f' code=0x{code.value:X} {sec:.1f}s cpu={c:.1f} core-s peak private={S.pv:.0f} MB ws={S.ws:.0f} MB | PC free {free():.1f} GB')
    if r: K.TerminateJobObject(job,1)
    S.on=False
    if not quiet:
        s=open(so,encoding='utf-8',errors='replace').read(); print('   studio said',len(s),'letters:',s[-500:].replace('\n',' | '))
    return d
if __name__=='__main__':
    print('login age min:',login_age(),'free',round(free(),1),exe()[0])
