# The smallest runner that loses nothing, doubles nothing and never lies (rules: RULES.md; R3 in a comment = rule 3). hurt.py attacks it.
# usage: run.py <folder> [Studios]     serves the jobs in that folder until a file `leave` lies there. An agent's side: send, wait, taken, stop below.
# The folder is the whole state. One job = up to five files, each made in one move:  k.3.job the call (it names its copy of the place)   k.3.tries one letter for each beginning
#   k.3.answer what was said, once and for ever   k.3.taken the agent has it   k.3.new.rbxl a save that was refused
import sys,os; HERE=os.path.dirname(os.path.abspath(__file__)); sys.path[:0]=[HERE,os.path.dirname(HERE),os.path.dirname(HERE)+'/fit']
import contextlib,hashlib,re,uuid,flags
from link import *
from save import save,sha,Refused
from leave import Own,alive,leftovers
SLICE=5                                    # s a question waits inside Studio before it says "still": far under the link's own limit, which would end the part itself
TRIES=3
OUT=re.compile(r'RequestAsync|PostAsync|GetAsync|HttpGet|Create\w*Async|Save\w*Async|Publish\w*Async|Upload|require')      # R4: words that can reach outside a copy

# ---------------------------------------------------------------- the agent's side: files only, so it does not matter whether a runner lives
def put(path,data):
    "a file that is there whole or not at all, and only if it was not there: True if it is ours"
    t=f'{path}.{uuid.uuid4().hex[:8]}'
    with open(t,'wb') as f: f.write(data); f.flush(); os.fsync(f.fileno())
    try: os.rename(t,path); return True                    # on Windows a rename never overwrites
    except FileExistsError: os.remove(t); return False
def read(path):
    try: return open(path,'rb').read()
    except FileNotFoundError: return None
def send(home,chat,parts,place,keep=True,target=None):
    "R6, R7. Gives (job, older): older = this is your same call from before the place changed; nothing new runs"
    text=json.dumps([chat,parts,place,keep,target],sort_keys=True); key=hashlib.sha1(text.encode()).hexdigest()[:12]; target=target or place
    while True:
        had=[int(f.split('.')[1]) for f in os.listdir(home) if f.startswith(key+'.') and f.endswith('.job')]; j=f'{home}/{key}.{max(had,default=0)}'
        now=read(place)
        if had and not os.path.exists(j+'.taken'):
            a=json.loads(read(j+'.answer') or b'{}'); older=sha(now).hex() not in (json.loads(read(j+'.job'))['found'],a.get('left'))
            if older: taken(j)
            return j,older
        copy=f'{home}/{uuid.uuid4().hex}.rbxl'; put(copy,now); was=now if target==place else read(target)
        j=f'{home}/{key}.{max(had,default=0)+1}'
        if put(j+'.job',json.dumps({'chat':chat,'parts':parts,'copy':copy,'found':sha(now).hex(),'target':target if keep else None,'over':was and sha(was).hex(),'at':time.time()}).encode()): return j,False
        os.remove(copy)                                    # the same call came twice in one moment: look again
def answered(j): return os.path.exists(j+'.answer')
def answer(j): return json.loads(read(j+'.answer'))
def taken(j): put(j+'.taken',b'')
def stop(j): return put(j+'.answer',b'{"says":"FAIL","why":"stopped"}')        # R5: whoever answers first has answered

# ---------------------------------------------------------------- the runner
class Gone(Exception): "this Studio is of no more use: end it, and the job begins again in a fresh copy"
class Wire(Link):
    dead=False
    def read(s):
        try: super().read()
        finally:
            with s.ev: s.dead=True; s.ev.notify_all()
    def ask(s,tool,a):
        with s.ev: s.n+=1; i=s.n
        s.send({"jsonrpc":"2.0","id":i,"method":"tools/call","params":{"name":tool,"arguments":a}}); return i
# R1. Whoever comes first makes the mark and starts the part; everybody waits for the result, a second time and a tenth time as well. In the wrong world it does nothing. One line, so errors name the agent's own line
ONCE='''local R=game:GetService("RunService") if not(%s) then return "early" end local K=_G.kit or {} _G.kit=K local p=K[%d] if not p then p={} K[%d]=p task.spawn(function() p.r={pcall(function() %s
end)} %s end) end local e=os.clock()+%d while not p.r and os.clock()<e do task.wait() end return p.r or "still"'''
WORLD={'Edit':'R:IsEdit()','Server':'R:IsRunning() and R:IsServer()','Client':'R:IsRunning() and R:IsClient()'}
DIRTY='Instance.new("Folder",workspace):Destroy()'          # R8: else a change of attributes alone counts as nothing (F114)
class Studio(Job):
    def __init__(s,hub,name):
        s.hub=hub; s.own=Own(hub.note); s.h=s.own.h; s.x=hub.x; s.places=0
        s.host=s.empty(hub.wire(),name); s.proc=K.OpenProcess(0x100000,False,s.own.pid); hub.note(f'ready {s.own.pid}')
    def start(s,args,name,exe=None): s.own.start(s.x,args,name); return s.own
    def lives(s): return K.WaitForSingleObject(w.HANDLE(s.proc),0)==0x102
    def ask(s,tool,a,limit,i):
        "one question. None: no answer in time, or the helper is gone. Studio tells nobody that it died, so we look ourselves (F237)"
        L=s.hub.wire(); end=time.time()+limit
        try: n=L.ask(tool,{'studio_id':i,**a})
        except OSError: return None
        while True:
            with L.ev:
                L.ev.wait_for(lambda:n in L.got or L.dead,.05)
                if n in L.got: d=L.got.pop(n); return ' '.join(c.get('text','') for c in d['result'].get('content',[])) if 'result' in d else 'ERR '+json.dumps(d)[:300]
            if not s.lives(): raise Gone('Studio died')
            if L.dead: return None
            if time.time()>end: s.hub.check(L); return None
    def open(s,src,name):
        s.places+=1; s.file=f'{s.hub.home}/open/{name}.rbxl'; shutil.copyfile(src,s.file); r=s.ask('open_place',{'file_path':os.path.abspath(s.file)},30,s.host)
        if not r or '"studio_id"' not in r: raise Gone(f'open_place: {r}')
        s.id=json.loads(r)['studio_id']
    def find(s):
        "a new helper may give new numbers; the file's name stays (F37)"
        try: s.id=next((x['id'] for x in s.hub.wire().studios() if os.path.basename(s.file)[:-5] in json.dumps(x)),s.id)
        except OSError: pass
    def part(s,n,world,code,limit):
        "R1, R2: asks until the part has its result, however often that takes. Gives (went well, value)"
        q={'datamodel_type':world,'timeout':900,'code':ONCE%(WORLD[world],n,n,code,DIRTY if world=='Edit' else '',SLICE)}; t=good=time.time(); there=False
        while True:
            r=s.ask('execute_luau',q,SLICE+3,s.id); ours=r=='still' or r and r[0]=='{'; now=time.time()
            if ours: there,t,good=True,t if there else now-(SLICE if r=='still' else 0),now
            if r and r[0]=='{': d=json.loads(r); return d['1'],d.get('2')
            if there and now-t>limit:
                if ours: return False,f'still running after {limit} s'
                if r is None: raise Gone(f'part {n} gave no sign for {limit} s: Luau that never waits?')
            # any other text: the game or the place is not there yet (5 s and more when Roblox refuses Studio's own Assistant, 429), or the link has lost it for a moment. We read no words in it (F39), we ask again
            if not ours and now-good>(limit+15 if r is None else 40): raise Gone(f'part {n}'+(f': {r[:120]}' if r else f' gave no sign for {limit} s: Luau that never waits?'))
            if not ours and r!='early': s.find()
            if r!='still': time.sleep(.02)
    def saved(s):
        "R8: takes the file away first, so what lies there afterwards is what Studio wrote just now"
        with contextlib.suppress(FileNotFoundError): os.remove(s.file)
        r=s.ask('save_place',{},60,s.id); b=read(s.file) or b''
        if not(b[:8]==b'<roblox!' and b[-9:]==b'</roblox>'): raise Gone(f'save_place: {r}, {len(b)} bytes')
        return b
    def close(s):
        if s.places>=100 or 'ending' not in (s.ask('close_place',{},15,s.id) or ''): raise Gone('does not close')
        for f in (s.file,s.file+'.lock'):
            with contextlib.suppress(OSError): os.remove(f)
    def end(s): K.TerminateJobObject(s.h,1); K.CloseHandle(s.h); K.CloseHandle(s.proc)
class Hub:
    def __init__(h,home):
        h.home=home; h.notes=home+'/studios.txt'; h.x=flags.exe('fps60'); h.lock=threading.RLock(); h.w=None; h.busy=set(); h.silent={}; os.makedirs(home+'/open',exist_ok=True)
        for f in os.listdir(home+'/open'):
            with contextlib.suppress(OSError): os.remove(f'{home}/open/{f}')
        threading.Thread(target=leftovers,args=(h.notes,),daemon=True).start()                                              # R9
    def note(h,t):
        with h.lock,open(h.notes,'a') as f: f.write(t+'\n')
    def wire(h):
        with h.lock:
            if not h.w or h.w.dead: h.w=Wire(h.x)
            return h.w
    def check(h,L):
        "a question stayed open. Does the helper still answer at all? If not it is ended, and all go on through a new one; never one that owns the port (R10)"
        if L.dead or 'result' in L.rpc('ping',{},5) or owner()==L.p.pid: return
        L.p.kill()
    def take(h):
        with h.lock:
            had=set(os.listdir(h.home)); jobs=[f[:-4] for f in had if f.endswith('.job') and f[:-4]+'.answer' not in had and f[:-4] not in h.busy]
            if not jobs: return None
            j=min(jobs,key=lambda k:os.path.getctime(f'{h.home}/{k}.job')); h.busy.add(j); return f'{h.home}/{j}'
    def done(h,j): h.busy.discard(os.path.basename(j))
    def say(h,j,says,why='',**more): put(j+'.answer',json.dumps({'says':says,'why':why,**more}).encode())
    def job(h,j,st):
        "one beginning of one job in a fresh copy. Raises Gone when it has to begin again"
        J=json.loads(read(j+'.job')); n=len(read(j+'.tries') or b''); out=any(OUT.search(c) for _,c,_ in J['parts'])
        if n>=(1 if out else TRIES): return h.say(j,'BROKEN',f'Studio or the tool failed {n} times; your files are as before'+(', but something may have gone out to the web' if out else ''))
        st.open(J['copy'],f'{os.path.basename(j)}.{n+1}'); values=[]; play=False
        with open(j+'.tries','ab') as f: f.write(b'x')                                                                      # R3, before the first part
        for k,(world,code,limit) in enumerate(J['parts'],1):
            if answered(j): return                                                                                          # stopped
            if world!='Edit' and not play:
                play=True; L=h.wire()
                with contextlib.suppress(OSError): L.ask('start_stop_play',{'studio_id':st.id,'is_start':True})             # its answer does not matter: the part itself asks whether the game is there
            try: ok,v=st.part(k,world,code,limit)
            except Gone as e:
                if 'no sign' in str(e) and h.silent.get(j)==k: return h.say(j,'FAIL',str(e))                                # twice at the same part: it is the code
                if 'no sign' in str(e): h.silent[j]=k
                raise
            values.append(v)
            if not ok: return h.say(j,'FAIL',f'part {k}: {v}',values=values)
        if not J['target']: return h.say(j,'OK',values=values)
        new=st.saved(); end=time.time()+5
        while True:
            try: return save(J['target'],J['over'] and bytes.fromhex(J['over']),new,j+'.answer',json.dumps({'says':'OK','why':'saved','values':values,'left':sha(new).hex()}).encode())      # R5
            except Refused as e: why=str(e)
            except OSError as e:
                if answered(j): return
                if e.winerror not in (32,80,1224,6800): raise
                if time.time()<end: time.sleep(.03); continue
                why=f'another program holds the file: {e.strerror}'
            put(j+'.new.rbxl',new); return h.say(j,'FAIL',f'not saved: {why}. Your version lies in {j}.new.rbxl',values=values)
    def serve(h,name):
        st=None
        while not os.path.exists(h.home+'/leave'):
            j=None
            try:
                if not st: st=Studio(h,name)
                j=h.take()
                if not j: time.sleep(.02); continue
                h.job(j,st); h.done(j); j=None; st.close()                                                                  # answered first, closed after
            except (Gone,OSError,ValueError,KeyError) as e:
                print(time.strftime('%H:%M:%S'),name,type(e).__name__,str(e)[:160],flush=True)
                if st: st.end()
                elif h.w: h.check(h.w)                                                                                      # no start came through: is it the helper?
                st=None
                if j: h.done(j)
        if st: st.end()
if __name__=='__main__':
    home=sys.argv[1]; h=Hub(home); T=[threading.Thread(target=h.serve,args=(f'lost{os.getpid()}-{k}',)) for k in range(int((sys.argv+['1'])[2]))]
    [t.start() for t in T]; [t.join() for t in T]
    if h.w and owner()!=h.w.p.pid: h.w.p.kill()
