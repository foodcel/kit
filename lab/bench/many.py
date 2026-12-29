"""many.py <window|headless|kit> <run> [agents] [home]: so many agents at once, one job each: change the place, play it, open the door, take a picture.
Everything new since the start counts: Studios, their helpers, kit itself. Close every Studio first. A second kit run with the same home finds its Studios warm.
Prints one line and adds it to out/mem.jsonl: all_done seconds, core_s processor, ram_all and ram_one GB really in use (USS) at the highest, ok = jobs that passed."""
import sys,subprocess,time,json,os,threading,shutil,psutil
HERE=os.path.dirname(os.path.abspath(__file__)); OUT=os.path.join(HERE,"out"); os.makedirs(OUT,exist_ok=True); os.chdir(OUT)
kind,run=sys.argv[1:3]; n=int(sys.argv[3]) if len(sys.argv)>3 else 10; home=sys.argv[4] if len(sys.argv)>4 else run; NAMES={'robloxstudiobeta.exe','robloxcrashhandler.exe','studiomcp.exe','kit.exe','msedgewebview2.exe'}
old=set(); base={p.pid:sum(p.cpu_times()[:2]) for p in psutil.process_iter()}; cpu={}; peak=[0,0]; on=True; studios=set()
def watch():
    while on:
        rss=0; live=0
        for p in psutil.process_iter(['name']):
            if p.pid in old or (p.info['name'] or '').lower() not in NAMES: continue
            try:
                if p.info['name'].lower()=='msedgewebview2.exe' and not any('robloxstudio' in q.name().lower() for q in p.parents()): old.add(p.pid); continue
                t=p.cpu_times(); cpu[p.pid]=t.user+t.system-base.get(p.pid,0); rss+=p.memory_info().rss if p.info['name'].lower()!='robloxstudiobeta.exe' else p.memory_info().private
                if p.info['name'].lower()=='robloxstudiobeta.exe': live+=1; studios.add(p.pid)
            except psutil.Error: pass
        peak[0]=max(peak[0],rss/2**30); peak[1]=max(peak[1],live); time.sleep(.15)
ram=[0,0,99]
def look():
    while on:
        u=[]; 
        for p in psutil.process_iter(['name']):
            if (p.info['name'] or '').lower()=='robloxstudiobeta.exe':
                try: u.append(p.memory_full_info().uss/2**30)
                except psutil.Error: pass
        ram[0]=max(ram[0],sum(u)); ram[1]=max(ram[1],max(u,default=0)); ram[2]=min(ram[2],psutil.virtual_memory().available/2**30); time.sleep(.2)
threading.Thread(target=watch,daemon=True).start(); threading.Thread(target=look,daemon=True).start(); free0=psutil.virtual_memory().available/2**30; t0=time.time(); env=dict(os.environ,KIT_HOME=os.path.join(OUT,'home-'+home))
if kind=='kit':
    exe=shutil.which('kit') or sys.exit('kit is not installed')
    for i in range(n): open(f'ten-{i}.luau','w').write(open(HERE+'/ten.luau').read().replace('opens the door',f'opens the door, agent {i} of {run}').replace('Mine',f'Mine{run}{i}'))
    ps=[subprocess.Popen([exe,'do',HERE+'/../../examples/Town.rbxl',f'ten-{i}.luau'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,encoding='utf8',env=env) for i in range(n)]
else: ps=[subprocess.Popen([sys.executable,'-I','-X','utf8',HERE+'/agent.py',kind,str(i),run],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,encoding='utf8') for i in range(n)]
done=[0]*n; said=['']*n
def wait(i):
    for l in ps[i].stdout:
        said[i]+=l
        if l.startswith('{') and '"done"' in l: done[i]=json.loads(l)['done']-t0
    ps[i].wait(); done[i]=done[i] or time.time()-t0
T=[threading.Thread(target=wait,args=(i,)) for i in range(n)]; [t.start() for t in T]
while not all(done) and time.time()-t0<560: time.sleep(.05)
on=False; total=time.time()-t0; time.sleep(.2)
ok=sum('"ok": true' in s if kind!='kit' else s.startswith('1 OK') for s in said); d=sorted(done)
r=dict(kind=kind,run=run,agents=n,ok=ok,all_done=round(max(d),1),middle=round((d[n//2-1]+d[n//2])/2,1),first=round(d[0],1),core_s=round(sum(cpu.values()),1),peak_gb=round(peak[0],2),studios_at_once=peak[1],studios=len(studios),free_before=round(free0,1),ram_all=round(ram[0],2),ram_one=round(ram[1],2),least_free=round(ram[2],1))
print(json.dumps(r),flush=True); open('mem.jsonl','a').write(json.dumps(r)+'\n'); open(f'said-{kind}-{run}.txt','w',encoding='utf8').write('\n====\n'.join(said))
