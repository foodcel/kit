# Do shadows stand in a picture without a window, at Studio's own level and at 21? One Studio per level, three light styles, sun and lamp.
# usage: python -I -X utf8 lab/two/shade.py q0|q21 <folder with shade-*.rbxl, made by shade.luau>      half a minute; pictures beside the places
import sys,os,json,time,base64
HERE=os.path.dirname(os.path.abspath(__file__)); sys.path[:0]=[os.path.join(HERE,'..'),os.path.join(HERE,'..','fit')]
import turn,link,flags; from link import *
Q,DIR=sys.argv[1:3]; T=time.time()
def say(*a): print(f'{time.time()-T:6.1f}s {Q}',*a,flush=True)
SCENE='''local function part(size,at,c) local p=Instance.new("Part") p.Anchored=true p.Size=size p.Position=at p.Color=c p.Material=Enum.Material.SmoothPlastic p.Parent=workspace return p end
part(Vector3.new(60,1,60),Vector3.new(0,210,0),Color3.new(.7,.7,.7)) part(Vector3.new(2,10,2),Vector3.new(5,215.5,0),Color3.new(.7,.7,.7))
local b=part(Vector3.one,Vector3.new(-3,217,0),Color3.new(1,.6,.3)) b.Material=Enum.Material.Neon b.CastShadow=false
local l=Instance.new("PointLight") l.Range=40 l.Brightness=3 l.Shadows=true l.Color=b.Color l.Parent=b b.Name="Bulb" return "stands"'''
flags.SETS['q21']={'DFIntDebugFRMQualityLevelOverride':'21'}
X=flags.exe('fps60+norest'+('+q21' if Q=='q21' else '')); link.own_folder=lambda:X
with turn.turn(gb=2,minutes=3,who='window'):
    J=Job(6000,minutes=2.5); J.x=X; L=Link(X); host=J.empty(L,f'shade{os.getpid()}')      # its number while no place is open
    try:
        for tech in 'Soft','Realistic','RealisticBest':
            p=copy(os.path.join(DIR,f'shade-{tech}.rbxl'),f'shade{os.getpid()}-{tech}')
            i=json.loads(L.call('open_place',{'studio_id':host,'file_path':p}))['studio_id']
            lua=lambda c:L.call('execute_luau',{'studio_id':i,'datamodel_type':'Edit','code':c},30)
            end=time.time()+30
            while lua('return 42').strip()!='42' and time.time()<end: time.sleep(.1)
            lua(SCENE)
            for clock in 15,0:
                lua(f'game.Lighting.ClockTime={clock} workspace.Bulb.PointLight.Enabled={str(clock==0).lower()} task.wait(.3) return 1')      # by day the sun alone
                for _ in range(3): r=L.rpc('tools/call',{'name':'screen_capture','arguments':{'studio_id':i,'datamodel_type':'Edit','capture_id':'x','camera_position':[0,240,28],'look_at_position':[0,211,0]}},40)
                c=[x for x in r.get('result',{}).get('content',[]) if x.get('type')=='image']
                if c: open(f'{DIR}/{Q}-{tech}-{clock}.jpg','wb').write(base64.b64decode(c[0]['data'])); say(tech,clock,'taken')
                else: say(tech,clock,'no picture',json.dumps(r)[:200])
            L.call('close_place',{'studio_id':i},30); time.sleep(.5)
    finally: J.end(); L.end()
