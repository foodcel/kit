# Attacks run.py with real Studios: agents send jobs, lose their shell, stop, send twice, others save into their files, and Studio, the runner and its link helper are ended at random.
# Then it counts from outside: in the files (read by Lune), in Studio's own logs, at a small web server. Never from what the runner prints.
# usage: hurt.py [seconds of sending, default 75] [Studios 2] [agents 10] [seconds between two kills 8] [seed]     one line per run goes to C:/tmp/kit-new/lost/ledger.txt
import sys,os; HERE=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,HERE)
from run import *
from leave import noted
from turn import turn,born
import glob,http.server,random
from collections import Counter
SEC,STUDIOS,AGENTS,GAP=(float(x) if '.' in x else int(x) for x in (sys.argv[1:5]+['75','2','10','8'][len(sys.argv[1:5]):])); SEED=int((sys.argv+['0']*6)[5]) or int(time.time())
HOME=f'C:/tmp/kit-new/lost/h{SEED}'; WORK=HOME+'/work'; os.makedirs(WORK); T0=time.time(); hits=Counter(); did=Counter(); jobs=[]; theirs=[]; lock=threading.Lock(); over=False; trouble=[]
def say(*a): print(f'{time.time()-T0:6.1f}s',*a,flush=True)
class Web(http.server.BaseHTTPRequestHandler):
    def do_POST(s): hits[s.path[1:]]+=1; s.rfile.read(int(s.headers.get('content-length',0))); s.send_response(200); s.end_headers(); s.wfile.write(b'yes')
    def log_message(s,*a): pass
class Server6(http.server.ThreadingHTTPServer): address_family=__import__('socket').AF_INET6          # Studio's `localhost` tries ::1 first (F165)
web=Server6(('::1',0),Web); threading.Thread(target=web.serve_forever,daemon=True).start()
# every part writes into Studio's log which job, which part and in which opened copy it ran (tok): so the log says from outside whether a part ran twice in one copy
def P(uid,n,code): return f'local t=workspace:GetAttribute("tok") print("KITRUN {uid} {n} "..tostring(t)) {code}'
def made(uid,kind):
    first='workspace:SetAttribute("tok",Random.new():NextInteger(1,2^31)) '; mark=f'Instance.new("Folder",workspace).Name="m_{uid}"'; E=lambda n,c,l=20:['Edit',P(uid,n,c),l]
    one=['Edit',first+P(uid,1,f'{mark} return "{uid}"'),20]
    if kind=='save': return [one,E(2,'return workspace:GetAttribute("tok")')]
    if kind=='attr': return [['Edit',first+P(uid,1,f'workspace:SetAttribute("a_{uid}",true) return "{uid}"'),20]]
    if kind=='game': return [one,['Server',P(uid,2,f'return workspace:FindFirstChild("m_{uid}")~=nil'),30],['Client',P(uid,3,'return game:GetService("Players").LocalPlayer.Name~=""'),30]]
    if kind=='long': return [one,['Server',P(uid,2,'task.wait(8) return "slept"'),30]]
    if kind=='error': return [one,E(2,'\n\nerror("oh")')]
    if kind=='endless': return [one,E(2,'while true do end',4)]
    if kind=='web': return [one,E(2,f'return game:GetService("HttpService"):RequestAsync({{Url="http://localhost:{web.server_port}/{uid}",Method="POST",Body="x"}}).Body')]
KINDS={'save':46,'attr':12,'game':14,'long':4,'error':8,'endless':2,'web':14}
def lune(*a): r=subprocess.run(['lune','run',HERE+'/his.luau',*a],capture_output=True,text=True,creationflags=0x08000000); assert r.returncode==0,r.stderr[:300]; return r.stdout
def somebody(place,name):
    "another program that saves into the same file, and is honest: it does not write over what came after it read"
    while True:
        a=read(place); t=f'{HOME}/his-{name}.rbxl'; open(t+'.in','wb').write(a); lune('add',t+'.in',name,t)
        if read(place)==a:
            try: os.replace(t,place); break
            except OSError: did['his save found our hand on the file']+=1
        time.sleep(.02)
    theirs.append((place,name)); did['somebody else saved']+=1
def agent(k):
    R=random.Random(SEED*100+k); place=f'{WORK}/a{k}.rbxl'; shutil.copy(HERE+'/../saved.rbxl',place); n=0
    while time.time()-T0<SEC and not over:
        n+=1; uid=f'{k}x{n}'; kind=R.choices(list(KINDS),KINDS.values())[0]; parts=made(uid,kind); j,older=send(HOME,f'agent{k}',parts,place); J={'uid':uid,'kind':kind,'place':place,'job':j,'t':time.time()}
        with lock: jobs.append(J)
        ev=R.choices(('','again','his','stop'),(66,20,10,4))[0]; at=time.time()+R.uniform(0,3)
        while not answered(j) and not over:
            if ev and time.time()>at:
                if ev=='again':
                    j2,old=send(HOME,f'agent{k}',parts,place); did['same call sent again']+=1
                    if j2!=j or old: trouble.append(f'{uid}: sent again, got {j2[-6:]} old={old}')
                if ev=='his': somebody(place,'H_'+uid); J['his']=True
                if ev=='stop': J['stopped']=stop(j); did['stopped']+=J['stopped']
                ev=''
            time.sleep(.02)
        J['sec']=time.time()-J['t']
        if over and not answered(j): return
        if ev=='again':                                        # the shell died just before it could print: the same call gets the same answer
            j2,old=send(HOME,f'agent{k}',parts,place); did['same call sent again']+=1
            if j2!=j or old: trouble.append(f'{uid}: sent again after its end, got {j2[-6:]} old={old}')
        taken(j)
def runner(): return subprocess.Popen([sys.executable,'-I','-X','utf8',HERE+'/run.py',HOME,str(STUDIOS)],stdout=open(HOME+'/run.out','a'),stderr=subprocess.STDOUT,creationflags=0x08000000|0x4000)
def end(p): h=K.OpenProcess(0x101001,False,p); K.TerminateProcess(w.HANDLE(h),1); K.WaitForSingleObject(w.HANDLE(h),20000); K.CloseHandle(h)
def helper(run):
    import psutil
    return next((c.pid for c in psutil.Process(run.pid).children() if c.name()=='StudioMCP.exe'),0)
def judge():
    bad=[]; said=Counter(); files=sorted({J['place'] for J in jobs}); has=json.loads(lune('list',*files)); runs=Counter(); packs=0
    for f in glob.glob(raw.LOGS+r'\*Studio*.log'):
        if os.path.getctime(f)>T0-5: text=open(f,encoding='utf8',errors='replace').read(); runs.update(m.groups() for m in re.finditer(r'KITRUN (\S+) (\d+) (\d+)',text)); packs+='KITRUN' in text and any('TexturePack' in l and 'FFlag' not in l for l in text.splitlines())
    if packs: bad.append(f'TEXTUREPACK lines in {packs} of our logs: an upload may have gone out')
    for (uid,n,tok),c in runs.items():
        if c>1: bad.append(f'{uid} part {n} ran {c} times in one copy')
    for J in jobs:
        uid,kind=J['uid'],J['kind']
        if not answered(J['job']): bad.append(f'{uid} {kind}: LOST, no answer'); continue
        a=answer(J['job']); s=a['says']; J['says']=s; said[f'{kind} {s}'+(' changed' if 'somebody else' in a['why'] else ' stopped' if a['why']=='stopped' else '')]+=1
        n=has[J['place']].count(('a_' if kind=='attr' else 'm_')+uid); want=int(s=='OK')
        if n!=want: bad.append(f'{uid} {kind}: {s} but {n} times in the file ({a["why"][:80]})')
        good={'error':'FAIL','endless':'FAIL'}.get(kind,'OK')
        if s!='BROKEN' and s!=good and not J.get('stopped') and not J.get('his'): bad.append(f'{uid} {kind}: says {s}: {a["why"][:160]}')
        if kind=='error' and s=='FAIL' and not J.get('stopped') and ':3: oh' not in a['why']: bad.append(f'{uid}: wrong error: {a["why"][:120]}')
        if s=='OK':
            v=a['values']; right={'save':v[1:]!=[None],'game':v[1:]==[True,True],'long':v[1:]==['slept'],'web':v[1:]==['yes']}.get(kind,True)
            if v[0]!=uid or not right: bad.append(f'{uid} {kind}: wrong values {str(v)[:100]}')
            toks=Counter(t for (u,_,t) in runs if u==uid)
            if len(made(uid,kind)) not in toks.values(): bad.append(f'{uid} {kind}: OK, but no copy in the logs ran all its parts: {dict(toks)}')
        if kind=='web' and (hits[uid]>1 or s=='OK' and hits[uid]!=1): bad.append(f'{uid}: the web was asked {hits[uid]} times, answer {s}')
    for place,name in theirs:
        if has[place].count(name)!=1: bad.append(f'somebody\'s save {name}: {has[place].count(name)} times in the file')
    for f in files:
        for x in has[f]:
            if x[:2]!='H_' and not any(J['uid']==x[2:] for J in jobs): bad.append(f'a mark of nobody: {x}')
    if left:=noted(HOME+'/studios.txt'): bad.append(f'Studios left behind: {left}')
    return bad,said,sum(len(read(J['job']+'.tries') or b'')>1 for J in jobs)
with turn(gb=1.3*STUDIOS,minutes=min(15,SEC/60+5),who='lost hurt'):
    T0=time.time(); run=runner(); R=random.Random(SEED); X=[threading.Thread(target=agent,args=(k,)) for k in range(AGENTS)]; [t.start() for t in X]; nxt=time.time()+GAP*1.5; lim=time.time()+SEC+150
    while any(t.is_alive() for t in X):
        time.sleep(.1)
        if run.poll() is not None: say('the runner ended by itself, code',run.returncode); did['runner ended by itself']+=1; run=runner()
        if time.time()>lim and not over: over=True; say('time is up, some jobs have no answer')
        if time.time()<nxt or time.time()-T0>SEC: continue
        nxt=time.time()+R.uniform(.4,1.6)*GAP; what=R.choices(('studio','runner','helper','helper hangs'),(45,25,22,8))[0]
        try: hp=helper(run)
        except Exception: continue
        if what!='studio' and hp and owner()==hp and len(on_port())>len(noted(HOME+'/studios.txt')): did['not killed: others hang on it']+=1; continue
        if what=='studio':
            ready={l.split()[1] for l in open(HOME+'/studios.txt') if l.startswith('ready')} if os.path.exists(HOME+'/studios.txt') else (); live=[p for p,_ in noted(HOME+'/studios.txt') if str(p) in ready] if ready else []       # signed in, and ours
            if not live: continue
            end(R.choice(live))
        elif what=='runner': run.kill(); run.wait(); run=runner()
        elif hp and what=='helper': end(hp)
        elif hp: h=K.OpenProcess(0x1F0FFF,False,hp); ctypes.WinDLL('ntdll').NtSuspendProcess(w.HANDLE(h)); K.CloseHandle(h)
        else: continue
        did['killed '+what]+=1
    open(HOME+'/leave','w').close()
    try: run.wait(60)
    except subprocess.TimeoutExpired: run.kill(); trouble.append('the runner did not leave')
    time.sleep(1)
bad,said,again=judge(); bad+=trouble; secs=sorted(J.get('sec',999) for J in jobs)
line=f'{time.strftime("%H:%M")} seed {SEED}: {len(jobs)} jobs, {STUDIOS} Studios, {sum(v for k,v in did.items() if k[:6]=="killed")} kills, {again} jobs begun more than once, {sum(v for k,v in said.items() if "BROKEN" in k)} BROKEN, middle {secs[len(secs)//2]:.1f} s, slowest {secs[-1]:.1f} s. WRONG: {len(bad)}'
print(line); print('  ',dict(did)); print('  ',dict(sorted(said.items()))); [print('   WRONG',b) for b in bad[:30]]
open('C:/tmp/kit-new/lost/ledger.txt','a').write(line+' | '+json.dumps(did)+' | '+json.dumps(said)+''.join('\n      '+b for b in bad[:30])+'\n'); sys.exit(bool(bad))
