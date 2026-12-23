# What does a dying Studio, a dying helper and a slow part look like from outside, and how fast? usage: kill.py time | save | end    15 to 30 s each, side by side, 1.6 GB each
import sys,os; sys.path.insert(0,os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from link import *
from turn import turn
import glob,statistics as st
T=time.time(); what=sys.argv[1]; name='lost-'+what
def say(*a): print(f'{time.time()-T:6.2f}s',*a,flush=True)
ONCE='''local K=_G.kit or {} _G.kit=K local p=K["%s"]
if not p then p={} K["%s"]=p task.spawn(function() p.r={pcall(function() %s
end)} end) end
local e=os.clock()+%s while not p.r and os.clock()<e do task.wait() end return p.r or "still"'''
def once(k,code,wait=20): return ONCE%(k,k,code,wait)
def begin(L,J):
    for n in range(4):
        try: return J.empty(L,name)
        except OSError as e: say('again:',str(e)[:90]); [end(p) for p in J.pids() if exe_of(p)=='robloxstudiobeta.exe']; time.sleep(1)
def end(p): h=K.OpenProcess(0x101001,False,p); K.TerminateProcess(w.HANDLE(h),1); K.WaitForSingleObject(w.HANDLE(h),20000); K.CloseHandle(h)
def log(word):
    for f in sorted(glob.glob(raw.LOGS+r'\*Studio*.log'),key=os.path.getctime)[-8:]:
        b=open(f,'rb').read()
        if word.encode() in b: return b.count(word.encode()),f
with turn(gb=1.6,minutes=2,who=name):
    J=Job(3000,minutes=2); L=Link(J.x)
    try:
        host=begin(L,J); say('empty'); file=copy('saved.rbxl',name); i=json.loads(L.call('open_place',{"studio_id":host,"file_path":file}))['studio_id']
        def lua(code,world='Edit',link=None,t=30,**k): return (link or L).call('execute_luau',{"studio_id":i,"datamodel_type":world,"code":code,**k},t)
        while 'is not connected' in lua('return 1'): time.sleep(.02)
        pid=next(p for p in J.pids() if exe_of(p)=='robloxstudiobeta.exe'); say('place answers')
        if what=='time':
            for k,lim,wait,part in (('a',1,20,3),('b',2,1,4),('c',900,1,4)):
                say(f'link limit {lim} s, we wait {wait} s, part {part} s:',lua(once(k,f'task.wait({part}) _G.{k}=(_G.{k} or 0)+1 return "done"',wait),timeout=lim)[-60:]); t=time.time()
                while time.time()-t<6 and 'done' not in (r:=lua(once(k,'',1))): pass
                say('   asked again:',r[:60],'ran:',lua(f'return _G.{k} or 0'))
            say('waits by event instead of by frame:'); 
            for word,code in (('frame',ONCE),):
                r=[]
                for n in range(30): t=time.perf_counter(); lua(code%(f'w{n}',f'w{n}','task.wait(.05) return 1',20)); r.append((time.perf_counter()-t)*1e3-50)
                say(f'   {word}: over the 50 ms of the part itself: middle {st.median(r):.1f} ms, slowest {max(r):.1f}')
            t=time.time(); lua('print("KITMARK-%d here")'%pid); 
            while not (f:=log(f'KITMARK-{pid}')) and time.time()-t<5: time.sleep(.005)
            say(f'a print is in the log file after {(time.time()-t)*1e3:.0f} ms, {f and f[0]} times')
        if what=='save':
            def look(): return f'file {os.path.getsize(file)} bytes' if os.path.exists(file) else 'NO FILE'
            def save(): t=time.perf_counter(); r=L.call('save_place',{"studio_id":i},30); return f'{r[:110]} | {(time.perf_counter()-t)*1e3:.0f} ms | {look()}'
            say('nothing changed:',save()); os.remove(file); say('file removed first, nothing changed:',save())
            lua('workspace:SetAttribute("Mine",1)'); say('only an attribute:',save())
            lua('workspace:SetAttribute("Mine",2) local f=Instance.new("Folder",workspace) f:Destroy()'); say('attribute and a folder made and gone:',save())
            for n in range(6):
                if os.path.exists(file): os.remove(file)
                lua(f'local f=Instance.new("Folder",workspace) f:Destroy() Instance.new("Folder",workspace).Name="N{n}"'); say('removed, dirtied:',save())
            L.call('start_stop_play',{"studio_id":i,"is_start":True}); os.path.exists(file) and os.remove(file); lua('Instance.new("Folder",workspace):Destroy()'); say('in a game:',save())
            # does a second save of the same state give the same bytes?
            a=open(file,'rb').read(); os.remove(file); lua('Instance.new("Folder",workspace):Destroy()'); say('same state again:',save(),'same bytes:',open(file,'rb').read()==a)
            t=time.time(); os.remove(file); say('close:',L.call('close_place',{"studio_id":i},30)[:80],f'{time.time()-t:.2f}s',look())
        if what=='end':
            say('play:',L.call('start_stop_play',{"studio_id":i,"is_start":True})[:60])
            while 'true' not in lua('return game:GetService("RunService"):IsRunning()','Server'): time.sleep(.05)
            th=threading.Thread(target=lambda:say('   the endless call:',lua(once('f',f'print("KITMARK-{pid} begins") while true do end'),'Server',t=5)[:100])); th.start(); time.sleep(.7)
            say('   the log has the mark:',(log(f'KITMARK-{pid} begins') or [0])[0]); c=J.cpu(); time.sleep(1); say(f'endless part: Studio burns {J.cpu()-c:.2f} cores'); say('   a small question to Edit:',lua('return 1',t=2)[:80]); th.join()
            got=[]; th=threading.Thread(target=lambda:got.append((lua('return 1',t=8),time.time()))); th.start(); time.sleep(.2); t=time.time(); end(pid); say(f'Studio ended by number, gone after {(time.time()-t)*1e3:.0f} ms')
            for n in range(20):
                s=[x['id'] for x in L.studios()]
                if host not in s and i not in s: break
                time.sleep(.2)
            say(f'   off the list after {time.time()-t:.1f} s'); th.join(); say('   the call under way:',got[0][0][:120],f'{got[0][1]-t:.1f} s after the end'); say('   a new call to the dead:',lua('return 1',t=3)[:160])
    finally: J.end(); L.end(); say('ended')
