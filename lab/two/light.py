# Is the light in a picture true? A white neon ball, a strong bloom, a corner that needs ambient occlusion: drawn without a window and with one,
# with Studio's own quality and with the level forced to 21 by a switch in OUR copy of its folder.
# Says for each picture: how long it took, the memory after it, its mean brightness (does the glow drift?); and the frames per second of the game.
# usage: python -I -X utf8 lab/two/light.py less|window q0|q21 [map]      one Studio, under a minute; `map`: the cleaned big map. Pictures in C:/tmp/kit-new/fit/light/
import sys,os,json,time,base64,io
from PIL import Image,ImageStat
HERE=os.path.dirname(os.path.abspath(__file__)); sys.path[:0]=[os.path.join(HERE,'..'),os.path.join(HERE,'..','fit')]
import turn,link,flags; from link import *
WAY,Q=sys.argv[1:3]; MAP='map' in sys.argv; SRC='C:/tmp/kit-new/fit/rs/real7-clean.rbxl' if MAP else 'saved.rbxl'; T=time.time(); OUTD='C:/tmp/kit-new/fit/light/'; os.makedirs(OUTD,exist_ok=True)
flags.SETS['q21']={'DFIntDebugFRMQualityLevelOverride':'21'}
def say(*a): print(f'{time.time()-T:6.1f}s {WAY} {Q}',*a,flush=True)
SCENE='''local L=game:GetService("Lighting") L.ClockTime=0 L.Brightness=2
local bl=Instance.new("BloomEffect") bl.Intensity=2 bl.Size=56 bl.Threshold=.5 bl.Parent=L
local n=Instance.new("Part") n.Shape=Enum.PartType.Ball n.Anchored=true n.Size=Vector3.new(4,4,4) n.Material=Enum.Material.Neon n.Color=Color3.new(1,1,1) n.Position=Vector3.new(0,220,-6) n.Parent=workspace
local w=Instance.new("Part") w.Anchored=true w.Size=Vector3.new(60,40,1) w.Color=Color3.new(.2,.2,.3) w.Position=Vector3.new(0,220,-14) w.Parent=workspace
return "stands"'''
ASK='''local out={} for _,k in {"QualityLevel","EditQualityLevel","FrameRateManager","GraphicsMode","AutoFRMLevel"} do local ok,v=pcall(function() return settings().Rendering[k] end) table.insert(out,k.."="..tostring(ok and v)) end
local ok,v=pcall(function() return UserSettings().GameSettings.SavedQualityLevel end) table.insert(out,"Saved="..tostring(ok and v)) return table.concat(out,", ")'''
X=flags.exe('fps60+norest'+('+q21' if Q=='q21' else '')); link.own_folder=lambda:X
with turn.turn(gb=4 if WAY=='window' else 2.6,minutes=4,who='window'):
    J=Job(6000,minutes=3); J.x=X; L=Link(X); name=f'light{os.getpid()}'; p=copy(SRC,name)
    try:
        if WAY=='window': i,_=J.window(L,p,name)
        else: i=json.loads(L.call('open_place',{'studio_id':J.empty(L,name),'file_path':p}))['studio_id']
        lua=lambda c,w='Edit':L.call('execute_luau',{'studio_id':i,'datamodel_type':w,'code':c},30)
        def pic(world,what,**k):
            row=[]
            for n in range(6):      # the first one starts the renderer
                t=time.time(); r=L.rpc('tools/call',{'name':'screen_capture','arguments':{'studio_id':i,'datamodel_type':world,'capture_id':'x',**k}},40); c=[x for x in r.get('result',{}).get('content',[]) if x.get('type')=='image']; t=time.time()-t
                if c: row.append(f"{t:.2f} s {sum(m[1] for m in J.mem())} MB {ImageStat.Stat(Image.open(io.BytesIO(base64.b64decode(c[0]['data']))).convert('L')).mean[0]:.2f}")
            if not c: return say('no picture',json.dumps(r)[:300])
            b=base64.b64decode(c[0]['data']); f=OUTD+f'{WAY}-{Q}-'+('map-' if MAP else '')+what+('.jpg' if b[:2]==b'\xff\xd8' else '.png'); open(f,'wb').write(b); say(what,'| '.join(row),f)
        end=time.time()+40
        while lua('return 42').strip()!='42' and time.time()<end: time.sleep(.1)
        say('open',sum(m[1] for m in J.mem()),'MB;',lua(SCENE)[:80] if not MAP else 'the map as it is'); at=dict(camera_position=[0,60,0],look_at_position=[60,20,60]) if MAP else dict(camera_position=[0,220,14],look_at_position=[0,220,-6])
        pic('Edit','edit',**at); L.call('start_stop_play',{'studio_id':i,'is_start':True},60); end=time.time()+40
        while 'true' not in lua('return game.Players.LocalPlayer~=nil and game.Players.LocalPlayer.Character~=nil','Client') and time.time()<end: time.sleep(.1)
        pic('Client','game',**at); say('in the game, frames in a second:',lua('local R=game:GetService("RunService") local n,t=0,os.clock() while os.clock()-t<2 do R.RenderStepped:Wait() n+=1 end return n/2','Client')[:20],'|',lua(ASK,'Client')[:60]); L.call('start_stop_play',{'studio_id':i,'is_start':False},40); J.say('at the end')
    finally: J.end(); L.end(); time.sleep(.5); os.remove(p)
    say('ended')
