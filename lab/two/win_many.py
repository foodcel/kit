# Does ONE Studio with a window take one place after another, like the ones without a window? Closed untouched, closed after a save, closed after a change that nobody saved.
# usage: win_many.py      about 45 s, needs 5 GB free
import sys,os,json,time
sys.path.insert(0,os.path.join(os.path.dirname(os.path.abspath(__file__)),'..'))
from link import *
T=time.time(); me=f'winmany{os.getpid()}'
def say(*a): print(f'{time.time()-T:6.1f}s',*a,flush=True)
if free()<5: sys.exit('less than 5 GB free: not now')
J=Job(6000,minutes=2); L=Link(J.x)
def mine(): return [(x['id'],bool(x.get('headless')),'open' if me in json.dumps(x) else json.dumps(x)[:160]) for x in L.studios() if me in json.dumps(x) or x['id']==i]
def ask(tool,**k): t=time.time(); r=L.call(tool,dict(studio_id=i,**k),12); return f'[{time.time()-t:.2f}s] '+r[:260]
def ready():
    t=time.time()
    while L.call('execute_luau',{"studio_id":i,"datamodel_type":"Edit","code":"return 1"},5).strip()!='1' and time.time()-t<10: time.sleep(.05)
    return f'answers after {time.time()-t:.2f}s'
try:
    i,pid=J.window(L,copy('saved.rbxl',me),me); say('window up;',ready())
    for n,how in enumerate(('untouched','changed, then saved','changed, not saved'),1):
        if n>1:
            say('   change:',ask('execute_luau',datamodel_type='Edit',code='Instance.new("Part",workspace).Name="Mine" return #workspace:GetChildren()'))
            if n==2: say('   save:',ask('save_place'))
        say(f'{n}. close, {how}:',ask('close_place')); time.sleep(.5); say('   process lives:',pid in J.pids(),'| on the list:',mine())
        if pid not in J.pids() or not mine(): break
        t=time.time(); r=ask('open_place',file_path=copy('saved.rbxl',f'{me}-{n+1}')); say('   next place:',r)
        try: i=json.loads(r[r.index('{'):])['studio_id']
        except (ValueError,KeyError): break
        say('  ',ready(),f'| {time.time()-t:.2f}s from open to answer | MB',sum(x[1] for x in J.mem()),'| processes',len(J.pids()),'| the same process:',pid in J.pids())
finally: J.end(); L.end(); say('ended')
