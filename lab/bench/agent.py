"""agent.py <window|headless> <n> <run>: what one agent does without kit: a Studio of its own, one job through Roblox's own MCP, close. One line of JSON."""
import sys,os,json,time
t0=time.time(); sys.path.insert(0,os.path.join(os.path.dirname(os.path.abspath(__file__)),'..'))
from link import *; from turn import turn
kind,n,run=sys.argv[1:4]; name=f'cmp-{kind[0]}{run}-{n}'; out=dict(kind=kind,n=int(n),run=run,ok=False,why='')
import io,contextlib
with contextlib.redirect_stdout(io.StringIO()):
  with turn(gb=3.0 if kind=='window' else 1.7,minutes=6,who=name):
    out['waited']=round(time.time()-t0,1); J=Job(4500,minutes=6); L=Link(J.x)
    try:
        f=copy(os.path.abspath(os.path.dirname(os.path.abspath(__file__))+'/../../examples/Town.rbxl'),name)
        if kind=='window': i,_=J.window(L,f,name)
        else: host=J.empty(L,name); i=json.loads(L.call('open_place',{"studio_id":host,"file_path":f}))['studio_id']
        end=time.time()+90
        def lua(code,world='Edit'): return L.call('execute_luau',{"studio_id":i,"datamodel_type":world,"code":code},30)
        def until(code,world):
            while 'true' not in (r:=lua(code,world)):
                if time.time()>end: raise TimeoutError(code+' -> '+r[:120])
                time.sleep(.05)
        until('Instance.new("Part",workspace).Name="Mine%s" return true'%n,'Edit')
        L.call('start_stop_play',{"studio_id":i,"is_start":True})
        until('local p=game.Players:GetPlayers()[1] return p~=nil and p.Character~=nil','Server')
        until('workspace.Laser.Enabled=true return true','Server'); until('return workspace.Door.Open.Value','Server'); until('return workspace:FindFirstChild("Mine%s")~=nil'%n,'Server')
        shot=L.call('screen_capture',{"studio_id":i,"datamodel_type":"Client","capture_id":"a"},30); out['shot']=shot[:60]; out['ok']='image' in shot or 'captured' in shot.lower()
        out['took']=round(time.time()-t0,1)
        if kind=='headless': L.call('close_place',{"studio_id":i},30)
    except BaseException as e: out['why']=repr(e)[:200]
    out['done']=time.time(); out['cpu']=round(J.cpu(),1); out['peak']=round(J.peak()); J.end()
print(json.dumps(out),flush=True); L.end()
