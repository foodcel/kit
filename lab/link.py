# THE STARTER: Studios in one job object (Job) and a tiny client for Studio's own link, StudioMCP.exe --stdio (Link). How to use it: README.md.
import ctypes,sys,os,time,json,subprocess,threading,shutil
from ctypes import wintypes as w
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import raw
from raw import K,U,SI,PI,EL,SA,PS,PMC,FT,free,login_age
class PIDL(ctypes.Structure): _fields_=[('a',w.DWORD),('n',w.DWORD),('ids',ctypes.c_size_t*64)]
class AC(ctypes.Structure): _fields_=[('u',ctypes.c_int64),('k',ctypes.c_int64),('pu',ctypes.c_int64),('pk',ctypes.c_int64),('pf',w.DWORD),('tp',w.DWORD),('ap',w.DWORD),('tt',w.DWORD)]
K.QueryInformationJobObject.argtypes=[w.HANDLE,ctypes.c_int,ctypes.c_void_p,w.DWORD,ctypes.c_void_p]
class Job:
    def __init__(s,cap_mb=3000,minutes=40):
        "cap_mb: all its Studios together; after so many minutes everything of this program ends, whatever hangs"
        s.h=K.CreateJobObjectW(None,None); e=EL(); e.b.flags=0x2000|0x200; e.jm=cap_mb*2**20; K.SetInformationJobObject(s.h,9,ctypes.byref(e),ctypes.sizeof(e))
        s.x=raw.exe()[1]; t=threading.Timer(minutes*60,lambda:(print('time is up, all ended',flush=True),K.TerminateJobObject(s.h,1),os._exit(9))); t.daemon=True; t.start()
    def start(s,args,name,exe=None): return raw.launch(exe or s.x,args,name,s.h)
    def empty(s,link,name,t=60):
        "starts one windowless Studio and gives its number on the link: the only new empty one, and our process the only new one on the link's port (F250, F251)"
        if K.WaitForSingleObject(raw.ONE,180000) not in (0,0x80): raise TimeoutError('another start holds the lock since 3 minutes')
        try:
            ids,pids=link.settled(t); me=s.start(['--headless'],name).pid; new,procs=link.settled(t,me)
            fresh=[x for x in new if x not in ids and new[x]]; came=set(procs)-set(pids)
            # list and port agree, so every process stands on the list, ours too, and ours is empty: the only new empty number is ours, whatever others start with a place meanwhile
            if len(fresh)!=1 or me not in came: raise OSError(f'{len(fresh)} new empty ones on the list, {len(came)} new processes: not sure which is mine, so nothing is opened. Try again')
            return fresh[0]
        finally: K.ReleaseMutex(raw.ONE)
    def window(s,link,place,name,t=60):
        """a Studio WITH a window, on the desktop nobody sees, from our own copy of Studio's folder, with its sound off before it comes back.
        `place` is a file of our own with a name nobody else has (see copy): so its line on the link's list is ours. Gives (number on the link, process)"""
        pid=s.start(['-localPlaceFile',place],name,own_folder()).pid; end=time.time()+t; i=None; f=os.path.splitext(os.path.basename(place.replace('\\','/')))[0]
        while time.time()<end:
            i=i or next((x['id'] for x in link.studios() if f in json.dumps(x)),None)
            if i and sound({pid},True).get(pid): return i,pid
            time.sleep(.1)
        raise OSError('not on the list' if not i else 'Windows shows no sound switch for it: no game may start here')
    def pids(s):
        l=PIDL(); K.QueryInformationJobObject(s.h,3,ctypes.byref(l),ctypes.sizeof(l),None); return [l.ids[i] for i in range(l.n)]
    def cpu(s):
        a=AC(); K.QueryInformationJobObject(s.h,1,ctypes.byref(a),ctypes.sizeof(a),None); return (a.u+a.k)/1e7
    def peak(s):
        e=EL(); K.QueryInformationJobObject(s.h,9,ctypes.byref(e),ctypes.sizeof(e),None); return e.pj/2**20
    def mem(s):
        r=[]
        for p in s.pids():
            h=K.OpenProcess(0x1010,False,p); m=PMC(); m.cb=ctypes.sizeof(m)
            if h and PS.GetProcessMemoryInfo(h,ctypes.byref(m),m.cb): r.append((p,round(m.priv/2**20),round(m.ws/2**20)))
            K.CloseHandle(h)
        return r
    def say(s,t): m=s.mem(); print(f'   {t}: {len(m)} process(es), private {sum(x[1] for x in m)} MB {[x[1] for x in m]}, ws {[x[2] for x in m]}, job peak {s.peak():.0f} MB, cpu {s.cpu():.1f} core-s, PC free {free():.1f} GB')
    def end(s): K.TerminateJobObject(s.h,1)
K.OpenProcess.argtypes=[w.DWORD,w.BOOL,w.DWORD]; K.CloseHandle.argtypes=[w.HANDLE]
def own_folder():
    "our own copy of the newest Studio (1.6 GB, 9 to 38 s, once). Windows keeps the sound switch per program path: ours can stay off without touching the owner's Studio"
    v,x=raw.exe(); d=raw.OUT+'studio-'+v.replace(',','.').replace(' ','')
    if not os.path.exists(d+'/ready'): shutil.copytree(os.path.dirname(x),d,dirs_exist_ok=True); open(d+'/ready','w').close()
    return (d+'/RobloxStudioBeta.exe').replace('/','\\')
class GUID(ctypes.Structure): _fields_=[('a',w.DWORD),('b',w.WORD),('c',w.WORD),('d',ctypes.c_ubyte*8)]
def guid(t): g=GUID(); ctypes.WinDLL('ole32').CLSIDFromString(ctypes.c_wchar_p('{'+t+'}'),ctypes.byref(g)); return ctypes.byref(g)
def com(p,n,*a):
    "calls entry n of a COM object's table"
    f=ctypes.cast(ctypes.cast(p,ctypes.POINTER(ctypes.c_void_p))[0],ctypes.POINTER(ctypes.c_void_p))[n]
    return ctypes.WINFUNCTYPE(ctypes.c_long,ctypes.c_void_p,*[ctypes.c_int if isinstance(x,int) else ctypes.c_void_p for x in a])(f)(p,*a)
def sound(pids,off=None):
    "{process: is its sound off} for those of `pids` that have a switch in Windows' mixer; off=True or False sets it"
    o=ctypes.WinDLL('ole32'); o.CoInitialize(None); P=ctypes.c_void_p; by=ctypes.byref; out={}; e=P(); l=P(); n=w.UINT()
    o.CoCreateInstance(guid('BCDE0395-E52F-467C-8E3D-C4579291692E'),None,23,guid('A95664D2-9614-4F35-A746-DE8DB63617E6'),by(e)); com(e,3,0,1,by(l)); com(l,3,by(n))
    for i in range(n.value):
        d=P(); m=P(); s=P(); k=ctypes.c_int(); com(l,4,i,by(d))
        if com(d,3,guid('77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F'),23,None,by(m)): continue
        com(m,5,by(s)); com(s,3,by(k))
        for j in range(k.value):
            c=P(); c2=P(); v=P(); p=w.DWORD(); b=w.BOOL()
            if com(s,4,j,by(c)) or com(c,0,guid('bfb7ff88-7239-4fc9-8fa2-07c950be9c6d'),by(c2)): continue
            com(c2,14,by(p))
            if p.value not in pids or com(c,0,guid('87CE5498-68D6-44E5-9215-6DA47EF883D8'),by(v)): continue
            if off is not None: com(v,5,int(off),None)
            com(v,6,by(b)); out[p.value]=bool(b.value)
    return out
PORT=13469                                                                                                  # the link's, one for the whole PC
def tcp():
    "Windows' own table of connections: (state, port here, port there, process)"
    n=w.DWORD(0); T=ctypes.WinDLL('iphlpapi').GetExtendedTcpTable; T(None,ctypes.byref(n),False,2,5,0); b=(w.DWORD*(n.value//4+600))(); n.value=ctypes.sizeof(b); T(b,ctypes.byref(n),False,2,5,0)
    for i in range(b[0]): st,_,lp,_,rp,pid=b[1+i*6:7+i*6]; yield st,(lp&255)<<8|lp>>8&255,(rp&255)<<8|rp>>8&255,pid
def on_port():
    "{Studio connected to the link's port: its connections}. One for each number on the link's list: an empty Studio with a place open has two, itself and the place"
    c={}
    for st,_,rp,pid in tcp():
        if st==5 and rp==PORT and exe_of(pid)=='robloxstudiobeta.exe': c[pid]=c.get(pid,0)+1
    return c
def owner(): "the helper that owns the port: all Studios of the PC go through it, also those of others (F254)"; return next((pid for st,lp,_,pid in tcp() if st==2 and lp==PORT),0)
def any_studio(): return 'RobloxStudioBeta' in subprocess.run(['tasklist','/fi','imagename eq RobloxStudioBeta.exe','/fo','csv','/nh'],capture_output=True,text=True,creationflags=0x08000000).stdout
def exe_of(pid):
    h=K.OpenProcess(0x1000,False,pid); s=ctypes.create_unicode_buffer(600); n=w.DWORD(600)
    if h: K.QueryFullProcessImageNameW(w.HANDLE(h),0,s,ctypes.byref(n)); K.CloseHandle(h)
    return os.path.basename(s.value).lower()
class Link:
    def __init__(s,x):
        s.p=subprocess.Popen([os.path.join(os.path.dirname(x),'StudioMCP.exe'),'--stdio'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,creationflags=0x08000000)
        s.born=time.time(); s.n=0; s.got={}; s.ev=threading.Condition(); threading.Thread(target=s.read,daemon=True).start()
        s.rpc('initialize',{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"lab","version":"0"}}); s.send({"jsonrpc":"2.0","method":"notifications/initialized"})
    def send(s,o): s.p.stdin.write((json.dumps(o)+'\n').encode()); s.p.stdin.flush()
    def read(s):
        for l in s.p.stdout:
            try: d=json.loads(l)
            except ValueError: continue
            with s.ev: s.got[d.get('id')]=d; s.ev.notify_all()
    def rpc(s,m,p,t=60):
        with s.ev: s.n+=1; i=s.n
        s.send({"jsonrpc":"2.0","id":i,"method":m,"params":p})
        with s.ev:
            if not s.ev.wait_for(lambda:i in s.got,t): return {'error':f'no answer in {t} s'}
            return s.got.pop(i)
    def call(s,tool,a=None,t=60):
        r=s.rpc('tools/call',{"name":tool,"arguments":a or {}},t)
        if 'result' not in r: return 'ERR '+json.dumps(r.get('error'))[:400]
        return ' '.join(c.get('text','<'+c.get('type','?')+f" {len(c.get('data',''))}>") for c in r['result'].get('content',[]))
    def studios(s):
        t=s.call('list_roblox_studios',{},20)
        if 'No Roblox Studio instances' in t: return []
        try: d=json.loads(t)
        except ValueError: raise OSError('the list of Studios failed: '+t[:200])      # never take a failed list for an empty one
        return d.get('studios',d) if isinstance(d,dict) else d
    def settled(s,t,me=None):
        "list and port when they agree twice in a row: as many numbers as connections, `me` among them. {number: empty and without a window}, {process: connections}"
        end=time.time()+t; last=None
        while time.time()<end:
            now={x['id']:bool(x.get('headless')) and 'not open' in json.dumps(x).lower() for x in s.studios()},on_port()
            # a fresh helper can say "none" for seconds while Studios are open (F28): believe it only when no Studio runs at all
            if now==last and len(now[0])==sum(now[1].values()) and (me is None or me in now[1]) and (now[0] or time.time()-s.born>10 or not any_studio()): return now
            last=now; time.sleep(.2)
        raise OSError(f'list ({len(now[0])}) and port ({sum(now[1].values())}) do not agree: not sure whose Studio is whose')
    def end(s,minutes=5):
        "end your own Studios first. Owns this helper the port, every other Studio of the PC hangs on it and would lose its link for seconds (F266): so it waits for them"
        end=time.time()+minutes*60; told=False
        while owner()==s.p.pid and (n:=len(on_port())):
            if not told: print(f'   {n} Studio(s) of others hang on this helper: it waits, {minutes} minutes at most',flush=True); told=True
            if time.time()>end: print(f'   {n} Studio(s) of others lose their link now, for up to 14 s',flush=True); break
            time.sleep(1)
        s.p.kill()
def copy(src,name):
    "a fresh copy of a place, src beside this file or with its whole path; gives the path back"
    p=raw.OUT+name+'.rbxl'; os.makedirs(raw.OUT,exist_ok=True); shutil.copy(os.path.join(raw.HERE,src),p); return p.replace('/','\\')
