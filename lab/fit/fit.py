# N warm windowless Studios behind ONE link, one line of jobs in a fixed mix (30 % small edit, 10 % edit of the big map, 35 % small game of 3 s,
# 15 % game of the big map, 10 % picture). Every job carries a number by lot that must come back. The clean-up runs behind the answer.
#   fit.py 2,4,6 60                      the climb: 60 s with 2 Studios, then 4, then 6. Books its memory at the desk (turn.py)
#   fit.py 4 60 new:flags=fps60 turns=2      old against new in turns: half of the Studios each way, side by side, the same jobs
# keys: seed=1  prio=below|normal  cpus=0 (logical processors per Studio, 0 = all)  close=close|save|kill  gb=1.4 (booked per Studio)  alone=0
#       kinds=a,b (only these)  threads=1 (which threads burn the processor)  flags=fps60+nopack (sets of flags.py)  new:<key>=<value> (what the second half gets)
import sys,os; HERE=os.path.dirname(os.path.abspath(__file__)); sys.path[:0]=[HERE,os.path.dirname(HERE)]
from link import *
from turn import turn,free as room
import flags,nopbr,random,glob,re,contextlib,statistics as st
raw.OUT='C:/tmp/kit-new/fit/rs/'                                # our own scratch, also for our copy of Studio's folder
REAL=raw.OUT+'real7-clean.rbxl'                                  # the owner's 19 MB map, never as it is: Studio would make texture packs on his account
if not os.path.exists(REAL): os.makedirs(raw.OUT,exist_ok=True); b=nopbr.clean(open('C:/AgentWork/kit-final/private/real7.rbxl','rb').read()); open(REAL,'wb').write(b)
MIX={'edit small':6,'edit real':2,'play small':7,'play real':3,'shot small':2}                     # of 20
K.OpenThread.restype=K.CreateToolhelp32Snapshot.restype=w.HANDLE
class PMC2(ctypes.Structure): _fields_=PMC._fields_+[('pws2',ctypes.c_size_t),('shc',ctypes.c_uint64)]           # with the PRIVATE working set (Windows 11)
class TE(ctypes.Structure): _fields_=[('n',w.DWORD),('u',w.DWORD),('tid',w.DWORD),('pid',w.DWORD),('b',ctypes.c_long),('d',ctypes.c_long),('f',w.DWORD)]
T0=time.time()
def say(*a): print(f'{time.time()-T0:6.1f}s',*a,flush=True)
class Bad(Exception): pass
class Link2(Link):
    lock=threading.Lock()
    def send(s,o):
        with s.lock: Link.send(s,o)
class Job2(Job):
    last=None
    def start(s,args,name,exe=None):          # runs under the start lock, so the one new log is ours
        had=set(glob.glob(raw.LOGS+r'\*Studio*.log')); s.last=Job.start(s,args,name,exe); s.log=[f for f in glob.glob(raw.LOGS+r'\*Studio*.log') if f not in had]; return s.last
def secs(h,f=K.GetProcessTimes):
    a=[FT() for _ in range(4)]; f(w.HANDLE(h),*[ctypes.byref(x) for x in a]); return sum((x.h<<32|x.l)/1e7 for x in a[2:])
def pc():
    "(busy, all) processor seconds of the whole PC since the start"
    a=[FT() for _ in range(3)]; K.GetSystemTimes(*[ctypes.byref(x) for x in a]); i,k,u=[(x.h<<32|x.l)/1e7 for x in a]; return k+u-i,k+u
def threads(pid):
    "{thread: (name Studio gave it, processor seconds)}"
    s=w.HANDLE(K.CreateToolhelp32Snapshot(4,0)); e=TE(); e.n=ctypes.sizeof(e); r={}; ok=K.Thread32First(s,ctypes.byref(e))
    while ok:
        if e.pid==pid and (h:=K.OpenThread(0x800,False,e.tid)):
            p=ctypes.c_wchar_p(); K.GetThreadDescription(w.HANDLE(h),ctypes.byref(p)); r[e.tid]=(p.value or '?',secs(h,K.GetThreadTimes)); K.CloseHandle(h)
        ok=K.Thread32Next(s,ctypes.byref(e))
    K.CloseHandle(s); return r
def burnt(a,b):
    "processor seconds by thread name between two looks"
    r={}
    for t,(n,c) in b.items(): n=re.sub(r'\d+','#',n); r[n]=r.get(n,0)+c-(a[t][1] if t in a else 0)
    return r
class Studio:
    def __init__(s,F,k,cfg): s.F=F; s.k=k; s.cfg=cfg; s.name=f'fit{os.getpid()}_{k}'; s.pi=None; s.logs=[]; s.warm()
    def warm(s):
        "a new empty Studio; only ever the one we started (Job.empty)"
        F=s.F
        with F.starting:
            if F.halt: raise SystemExit(F.halt)
            t=time.time(); F.J.x=flags.exe(s.cfg['flags']) if 'flags' in s.cfg else F.x
            for a in range(4):
                was=F.J.last
                try: s.id=F.J.empty(F.L,s.name); break
                except TimeoutError as e: F.halt=f'a sign-in hangs, no start more: {e}'; F.stop=True; say(F.halt); raise SystemExit(F.halt)      # is the PC signed out? One more start could only make it worse
                except OSError as e:
                    if F.J.last is not was: K.TerminateProcess(F.J.last.p,1); K.WaitForSingleObject(F.J.last.p,5000)      # started, but not sure which number is its own
                    say(f'Studio {s.k}: {e}'); time.sleep(1)
            else: raise SystemExit('no Studio')
            s.pi=F.J.last; s.places=0; s.gbs=s.wsgbs=0.; s.start=time.time()-t; F.starts.append(s.start); s.logs+=F.J.log
        s.tune(); return s.start
    def tune(s):
        c=os.cpu_count(); n=int(s.cfg.get('cpus',0)) or c
        K.SetPriorityClass(s.pi.p,0x20 if s.cfg.get('prio')=='normal' else 0x4000); K.SetProcessAffinityMask(s.pi.p,ctypes.c_size_t(sum(1<<(s.k*n+i)%c for i in range(n))))
    def mem(s): m=PMC2(); m.cb=ctypes.sizeof(m); PS.GetProcessMemoryInfo(s.pi.p,ctypes.cast(ctypes.byref(m),ctypes.POINTER(PMC)),m.cb); return m.priv/2**30,m.pws2/2**30
    def end(s): K.TerminateProcess(s.pi.p,1); K.WaitForSingleObject(s.pi.p,5000)
    def call(s,tool,a,t):
        "one call; a dead Studio is told at once, the link never tells it (F237)"
        box=[]; threading.Thread(target=lambda:box.append(s.F.L.call(tool,a,t)),daemon=True).start(); e=time.time()+t+1
        while time.time()<e:
            if box: return box[0]
            if K.WaitForSingleObject(s.pi.p,3)==0: raise Bad('its Studio is dead')
        raise Bad(f'{tool}: no answer in {t} s')
    def lu(s,i,code,dm='Edit',t=20):
        r=s.call('execute_luau',{"studio_id":i,"datamodel_type":dm,"code":code},t)
        if r.startswith('ERR'): raise Bad(r[:120])
        return r[:300]
    def job(s,k,kind,n,mark):
        i=None; src=REAL if 'real' in kind else 'saved.rbxl'; f=copy(src,f'{s.name}_{s.places%3}'); s.places+=1; mark('copy')
        r=s.call('open_place',{"studio_id":s.id,"file_path":f},60)
        try: i=json.loads(r)['studio_id']
        except Exception: raise Bad('open: '+r[:200])
        mark('open'); e=time.time()+25
        while 'is not connected' in s.lu(i,'return 1'):
            if time.time()>e: raise Bad('never connected')
            time.sleep(.02)
        mark('connect'); need(s.lu(i,f'assert(workspace:GetAttribute("lot")==nil,"dirty") workspace:SetAttribute("lot",{n}) return workspace:GetAttribute("lot")*2'),n*2,'edit'); mark('edit')
        if 'shot' in kind:
            g=s.call('screen_capture',{"studio_id":i,"datamodel_type":"Edit","capture_id":f"s{k}"},30)
            if '<image' not in g: raise Bad('shot: '+g[:200])
            mark('shot')
        if 'play' in kind:
            g=s.call('start_stop_play',{"studio_id":i,"is_start":True},60)
            if 'tarted' not in g: raise Bad('play: '+g[:200])
            mark('play'); e=time.time()+15
            while 'true' not in s.lu(i,'return game.Players:GetPlayers()[1]~=nil','Server',8):
                if time.time()>e: raise Bad('no player')
                time.sleep(.05)
            need(s.lu(i,f'return workspace:GetAttribute("lot")+1','Server'),n+1,'server'); need(s.lu(i,'return workspace:GetAttribute("lot")+2','Client'),n+2,'client'); mark('both sides')
            time.sleep(3); mark('game 3 s'); need(s.lu(i,'return workspace:GetAttribute("lot")+3','Server'),n+3,'server again'); mark('one line')
        return i
    def close(s,i):
        how=s.cfg.get('close','close')
        if how=='kill': s.end(); s.warm(); return
        if how=='save': s.call('save_place',{"studio_id":i},40)
        r=s.call('close_place',{"studio_id":i},40)
        if 'true' not in r: raise Bad('close: '+r[:120])
def need(got,want,what):
    if str(want) not in got: raise Bad(f'{what}: wanted {want}, got {got[:120]!r}')
class Fleet:
    "Studios in one job object behind one link; `with Fleet(gb) as F: F.grow(4); F.run(60)`"
    def __init__(s,gb,minutes): s.J=Job2(int(gb*1024*1.5)+2500,minutes=minutes); s.x=s.J.x; s.L=Link2(s.x); s.S=[]; s.starting=threading.RLock(); s.on=True; s.low=0; s.stop=False; s.halt=''; s.starts=[]; threading.Thread(target=s.watch,daemon=True).start()
    def __enter__(s): return s
    def __exit__(s,*a):
        s.on=False
        with s.starting:                                    # nobody is ended in the middle of a sign-in
            t=time.time()
            while s.halt and raw.signing_in() and time.time()-t<200: time.sleep(1)
            s.halt=s.halt or 'the end'; s.J.end()
        [K.WaitForSingleObject(x.pi.p,5000) for x in s.S]; s.L.end()
        for f in glob.glob(raw.OUT+f'fit{os.getpid()}_*.rbxl*'):
            with contextlib.suppress(OSError): os.remove(f)
    def grow(s,n,cfgs=({},)):
        while len(s.S)<n: s.S.append(Studio(s,len(s.S),cfgs[len(s.S)%len(cfgs)]))
        say(f'{n} Studios; warm after',[round(x.start,1) for x in s.S],'s; empty',[round(x.mem()[0],2) for x in s.S],'GB; free (memory, promised)',[round(x,1) for x in room()])
    def less(s,n):
        while len(s.S)>n: x=s.S.pop(); time.sleep(.2); x.end()
    def watch(s):
        s.pings=[]; s.late=[]; s.frees=[]; s.sum=[]; t=time.time(); n=0
        while s.on:
            time.sleep(.1); d=time.time()-t; t+=d; s.late.append(d-.1); n+=1; m=[x.mem() for x in s.S if x.pi]
            for x,(p,ws) in zip([x for x in s.S if x.pi],m): x.gbs+=p*d; x.wsgbs+=ws*d
            f=room(); s.frees.append(f); s.sum.append((sum(a for a,_ in m),sum(b for _,b in m)))
            if f[0]<s.low and not s.stop: s.stop=True; say(f'free memory {f[0]:.1f} GB is under {s.low}: this step ends')
            if n%20==0: threading.Thread(target=s.ping,daemon=True).start()
    def ping(s): t=time.time(); s.L.call('list_roblox_studios',{},20); s.pings.append(time.time()-t)
    def run(s,sec,seed=1,kinds=None,low=2.5,look=False):
        "all Studios work off the same line of jobs for `sec` seconds; gives the finished ones"
        R=random.Random(seed); deck=[]; done=[]; faults=[]; spans=[]; book=threading.Lock(); s.stop=False; s.low=low; s.pings.clear(); s.late.clear(); s.frees.clear(); s.sum.clear(); end=time.time()+sec
        def nextjob():
            with book:
                if s.stop or time.time()>end: return None
                if not deck: deck.extend(k for k,n in MIX.items() for _ in range(n) if not kinds or k in kinds); R.shuffle(deck)
                return len(done)+len(faults),deck.pop(),R.randint(1000,9999)
        def serve(x):
            try: work(x)
            finally: spans.append(time.time()-t if s.stop else max(sec,time.time()-t))      # a thread that died counts as idle
        def work(x):
            while j:=nextjob():
                k,kind,n=j; t0=t=time.time(); c0=c=secs(x.pi.p); g0,ws0=x.gbs,x.wsgbs; ph=[]; seen=threads(x.pi.pid) if look else None
                def mark(name):
                    nonlocal t,c,seen
                    a,b=time.time(),secs(x.pi.p); th=None
                    if look: now=threads(x.pi.pid); th=burnt(seen,now); seen=now
                    ph.append((name,a-t,b-c,th)); t,c=a,b
                try: i=x.job(k,kind,n,mark); ans=time.time()-t0; pid=x.pi.pid; x.close(i); x.pi.pid==pid and mark('close')
                except Exception as e:          # also a file that is held, not only what Studio answers
                    faults.append((kind,x.k,str(e))); say(f'FAULT {kind} on Studio {x.k}: {e}'); x.end(); x.warm(); continue
                killed=x.pi.pid!=pid; done.append(dict(kind=kind,k=x.k,cfg=x.k%2,ans=ans,busy=time.time()-t0,cpu=(sum(p[2] for p in ph) if killed else c-c0)+(secs(x.pi.p) if killed else 0),gbs=None if killed else x.gbs-g0,wsgbs=None if killed else x.wsgbs-ws0,ph=ph))
                if x.places>=60: x.end(); x.warm()
        b0=pc(); c0=s.J.cpu(); t=time.time(); th=[threading.Thread(target=serve,args=(x,)) for x in s.S]; [a.start() for a in th]; [a.join(max(0,end-time.time())) for a in th]
        b1=pc(); ours=(s.J.cpu()-c0)/(time.time()-t); full=(b1[1]-b0[1])/(time.time()-t)          # without the last seconds, when Studios run dry
        [a.join() for a in th]; T=time.time()-t; s.low=0
        return dict(n=len(s.S),T=T,done=done,faults=faults,busy=(b1[0]-b0[0])/(b1[1]-b0[1]),ours=ours,all=full,used=sum(d['busy'] for d in done)/max(.1,sum(spans)),starts=s.starts[:],pings=s.pings[:],late=s.late[:],frees=s.frees[:],sum=s.sum[:],logs=[f for x in s.S for f in x.logs])
def top(v,q=.5): v=sorted(v); return v[min(len(v)-1,int(len(v)*q))] if v else 0
def rate(done,n):
    "jobs an hour of n Studios that work without a pause, for exactly our mix: free of the lot and of the last seconds of a run. Only runs that finished the same kinds compare"
    b={k:st.mean(d['busy'] for d in done if d['kind']==k) for k in MIX if any(d['kind']==k for d in done)}; a=sum(MIX[k] for k in b)
    return n*3600*a/sum(MIX[k]*v for k,v in b.items()) if b else 0
def hour(r): "the same, less the time that faults and new starts took"; return rate(r['done'],r['n'])*r['used']
def missing(done): return [k for k in MIX if not any(d['kind']==k for d in done)]
def kinds(done):
    for k in MIX:
        q=[d for d in done if d['kind']==k]
        if q: g=[d for d in q if d['gbs'] is not None]; print(f"   {k:10} {len(q):3} jobs: answer {top([d['ans'] for d in q]):5.2f} s (slowest {max(d['ans'] for d in q):5.2f}), Studio busy {st.mean(d['busy'] for d in q):5.2f} s, {st.mean(d['cpu'] for d in q):5.2f} core-s"+(f", {st.mean(d['gbs'] for d in g):5.1f} GB-s promised, {st.mean(d['wsgbs'] for d in g):5.1f} in memory" if g else ''))
def per(done,f):
    b={k:st.mean(f(d) for d in done if d['kind']==k) for k in MIX if any(d['kind']==k for d in done)}; return sum(MIX[k]*v for k,v in b.items())/sum(MIX[k] for k in b)
def show(r):
    d=r['done']
    if not d: print('nothing finished'); return
    print(f"== {r['n']} Studios: {hour(r):.0f} jobs an hour ({len(d)} finished in {r['T']:.0f} s, faults {len(r['faults'])}, {(1-r['used'])*100:.0f} % of the time lost{', NONE of '+', '.join(missing(d))+': do not compare' if missing(d) else ''}); {per(d,lambda x:x['cpu']):.1f} core-s a job; PC {r['busy']*100:.0f} % busy, ours {r['ours']:.1f} of {r['all']:.0f} processors, others {r['busy']*r['all']-r['ours']:.1f}")
    print(f"   memory ours, middle and peak: promised {top([x[0] for x in r['sum']]):.1f}, {max(x[0] for x in r['sum']):.1f} GB; held {top([x[1] for x in r['sum']]):.1f}, {max(x[1] for x in r['sum']):.1f} GB; PC free at least {min(f[0] for f in r['frees']):.1f} GB, promise left {min(f[1] for f in r['frees']):.1f}")
    one=[p[1] for x in d for p in x['ph'] if p[0]=='one line']; print(f"   link: list call {top(r['pings'])*1000:.0f} ms (slowest {max(r['pings'] or [0])*1000:.0f}), one line in a running game {top(one)*1000:.0f} ms (slowest {max(one or [0])*1000:.0f}); a program that sleeps 100 ms wakes late by {top(r['late'],.99)*1000:.0f} ms (99 of 100), {max(r['late'])*1000:.0f} at worst")
    kinds(d)
def phases(done,look=False):
    for k in MIX:
        q=[d for d in done if d['kind']==k]
        for name in dict.fromkeys(p[0] for d in q for p in d['ph']):
            v=[p for d in q for p in d['ph'] if p[0]==name]; line=f"   {k:10} {name:10} {top([p[1] for p in v]):5.2f} s (slowest {max(p[1] for p in v):5.2f}), {st.mean(p[2] for p in v):5.2f} core-s"
            if look:
                a={}
                for p in v:
                    for n,c in (p[3] or {}).items(): a[n]=a.get(n,0)+c/len(v)
                line+='  '+', '.join(f'{n} {c:.2f}' for n,c in sorted(a.items(),key=lambda x:-x[1])[:7] if c>=.01)
            print(line)
def versus(d,cfgs):
    "the odd Studios have the new way: one line for each half, and its jobs"
    for c in (0,1):
        q=[x for x in d if x['cfg']==c]
        if q: print('OLD' if c==0 else 'NEW',cfgs[c],f"{rate(q,1):.0f} jobs an hour per Studio, {per(q,lambda x:x['cpu']):.2f} core-s a job, {len(q)} jobs",flush=True); yield q
def logs(files):
    "counts only: Studio's log holds the account name, so no line is ever shown"
    b=b''.join(open(f,'rb').read() for f in files if os.path.exists(f)); print('   in the logs:',', '.join(f'{n} {len(re.findall(p,b))}' for n,p in (('429',rb'\b429\b'),('texture pack',rb'(?i)texture ?pack'),('10 s after teardown',rb'left 10 s'),('HttpError',rb'HttpError'))))
def main():
    a=[x for x in sys.argv[1:] if '=' not in x]; o=dict(x.split('=',1) for x in sys.argv[1:] if '=' in x); steps=[int(x) for x in a[0].split(',')]; sec=float(a[1]) if len(a)>1 else 60
    old={k:o[k] for k in ('flags','prio','cpus','close') if k in o}; cfgs=[old]
    new={k[4:]:v for k,v in o.items() if k.startswith('new:')}
    if new: cfgs=[old,old|new]
    gb=max(steps)*float(o.get('gb',1.4)); look=o.get('threads')=='1'; mins=min(15,(len(steps)*int(o.get('turns',1))*(sec+20)+max(steps)*9)/60+1)
    if o.get('alone')=='1': mins=min(mins,5)
    print(time.strftime('%d %b %H:%M:%S'),' '.join(sys.argv[1:]),'| login age',round(login_age() or -1,1),'min | free',[round(x,1) for x in room()],flush=True)
    with turn(gb=gb,minutes=mins,who='fit',alone=o.get('alone')=='1'):
        with Fleet(gb,mins+1) as F:
            out=[]
            for n in steps:
                F.grow(n,cfgs)
                for k in range(int(o.get('turns',1))):
                    r=F.run(sec,int(o.get('seed',1))+k,o['kinds'].split(',') if 'kinds' in o else None,look=look); out.append(r); show(r)
            d=[x for r in out for x in r['done']]
            if new:
                for q in versus(d,cfgs): kinds(q); phases(q,look)
            else: phases(d,look)
            logs(sorted({f for r in out for f in r['logs']}))
            os.makedirs(raw.OUT,exist_ok=True); json.dump(out,open(raw.OUT+f"fit-{time.strftime('%H%M%S')}.json",'w'))
    print(time.strftime('%H:%M:%S'),'end',flush=True)
if __name__=='__main__': main()
