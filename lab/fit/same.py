# Does a game behave the same with a set of flags, and what does it burn while it only waits? One Studio per set, one after the other.
# usage: same.py - fps60 fps60+nopack        ("-" = the installed Studio)      about 25 s each, 1.6 GB
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from fit import *
FPS='local n,t=0,os.clock() local c=game:GetService("RunService").%s:Connect(function() n+=1 end) task.wait(1) c:Disconnect() return math.floor(n/(os.clock()-t)+.5)'
WAIT='local a={} for _,w in {0,.01,.03,.1,.5} do local t=os.clock() for i=1,5 do task.wait(w) end a[#a+1]=string.format("%.1f",(os.clock()-t)/5*1000) end return table.concat(a," ")'
FALL='local p=Instance.new("Part") p.Position=Vector3.new(500,1000,500) p.Parent=workspace local t=workspace.DistributedGameTime task.wait(1.5) local d,v,s=1000-p.Position.Y,-p.AssemblyLinearVelocity.Y,workspace.DistributedGameTime-t p:Destroy() return string.format("fell %.1f, speed %.1f after %.3f s: should be %.1f and %.1f",d,v,s,workspace.Gravity*s*s/2,workspace.Gravity*s)'
HOP='local h=game.Players:GetPlayers()[1].Character:WaitForChild("Humanoid",5) local r=h.RootPart local y,top,n=r.Position.Y,0,0 h.Jump=true local t=os.clock() while os.clock()-t<1.2 do task.wait() top=math.max(top,r.Position.Y-y) n+=1 end return string.format("jump %.2f high, %d looks",top,n)'
RUN='local t=os.clock() local x=0 for i=1,2e7 do x+=i%7 end return string.format("%.0f ms",(os.clock()-t)*1000)'
def burn(x,s=4): c=secs(x.pi.p); t=time.time(); time.sleep(s); return f'{(secs(x.pi.p)-c)/(time.time()-t)*100:.0f} %'
with turn(gb=1.7,minutes=len(sys.argv),who='fit same'):
    for name in sys.argv[1:]:
        with Fleet(2,3) as F:
            F.grow(1,[{} if name=='-' else {'flags':name}]); x=F.S[0]; time.sleep(3); print(f'== {name}: empty burns',burn(x))
            i=json.loads(x.call('open_place',{"studio_id":x.id,"file_path":copy('saved.rbxl',x.name+'_s')},60))['studio_id']
            while 'is not connected' in x.lu(i,'return 1'): time.sleep(.05)
            time.sleep(2); print('   place open burns',burn(x),'frames',x.lu(i,FPS%'Heartbeat')); t=time.time()
            x.call('start_stop_play',{"studio_id":i,"is_start":True},60); print(f'   game started in {time.time()-t:.1f} s'); time.sleep(4); a=threads(x.pi.pid); print('   game waits, burns',burn(x),{n:round(c/4,2) for n,c in sorted(burnt(a,threads(x.pi.pid)).items(),key=lambda q:-q[1])[:4]})
            for w_ in ('Server','Client'):
                print('  ',w_,'frames: heartbeat',x.lu(i,FPS%'Heartbeat',w_),'physics',x.lu(i,FPS%'Stepped',w_),*(['drawing',x.lu(i,FPS%'RenderStepped',w_)] if w_=='Client' else []),'| task.wait 0 10 30 100 500 ms gives',x.lu(i,WAIT,w_),'|',x.lu(i,FALL,w_),'| loop',x.lu(i,RUN,w_))
            print('   ',x.lu(i,HOP,'Client'),flush=True); logs(x.logs)
