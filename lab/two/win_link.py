# Try 2: a Studio WITH a window, on a desktop nobody sees, driven only by Studio's own link: edit, true light, a phone's screen, play, both sides, click, key, picture, stop. No other tool, no plugin.
# `less` does the same work in a Studio without a window, to compare. `second` asks at the end whether the one with a window takes a second place.
# usage: win_link.py window|less [second]      needs 5 GB free
import sys,os,json,time,base64
sys.path.insert(0,os.path.join(os.path.dirname(os.path.abspath(__file__)),'..'))
from link import *
T=time.time(); WAY=sys.argv[1]; OUTD=raw.OUT+'win/'; os.makedirs(OUTD,exist_ok=True)
def say(*a): print(f'{time.time()-T:6.1f}s',*a,flush=True)
SCENE='''local q=Instance.new("LocalScript") q.Name="RbxCharacterSounds" q.Source="" q.Parent=game:GetService("StarterPlayer"):WaitForChild("StarterPlayerScripts")
local g=Instance.new("ScreenGui") g.Name="Shop" g.Parent=game:GetService("StarterGui")
local b=Instance.new("TextButton") b.Name="Buy" b.Text="Buy" b.TextSize=30 b.Size=UDim2.fromOffset(160,60) b.Position=UDim2.new(1,-180,1,-90) b.Parent=g
local s=Instance.new("LocalScript") s.Source="local n=0 script.Parent.Buy.Activated:Connect(function() n+=1 script.Parent.Buy.Text='Bought '..n end)" s.Parent=g
local L=game:GetService("Lighting") L.ClockTime=0 L.Ambient=Color3.new() L.OutdoorAmbient=Color3.new()
local bl=Instance.new("BloomEffect") bl.Intensity=1 bl.Size=56 bl.Threshold=.8 bl.Parent=L
local w=Instance.new("Part") w.Anchored=true w.Size=Vector3.new(60,40,1) w.Color=Color3.new(.1,.1,.1) w.Position=Vector3.new(0,220,-12) w.Parent=workspace
local n=Instance.new("Part") n.Shape=Enum.PartType.Ball n.Anchored=true n.Size=Vector3.new(4,4,4) n.Material=Enum.Material.Neon n.Color=Color3.fromRGB(255,60,60) n.Position=Vector3.new(0,220,-6) n.Parent=workspace
return "scene stands"'''
PHONE='''local s=game:GetService("StudioDeviceSimulatorService") local l=s:GetDeviceListAsync() local pick for _,d in l do if string.find(string.lower(d),"iphone") then pick=pick or d end end pick=pick or l[1]
local r={devices=#l,pick=pick} local function try(k,f) local ok,e=pcall(f) r[k]=ok and "ok" or tostring(e) end
try("device",function() s:SetDeviceAsync(pick) end) try("orientation",function() s:SetOrientationAsync(Enum.ScreenOrientation.LandscapeRight) end) try("size",function() s:SetResolutionAsync(844,390) end)
try("scale",function() workspace:SetAttribute("OldScale",s:GetScalingModeAsync().Name) s:SetScalingModeAsync(Enum.DeviceSimulatorScalingMode.ActualResolution) end)      -- else the picture shrinks to fit Studio's window
local v=workspace.CurrentCamera.ViewportSize r.view=v.X.."x"..v.Y return r'''
def work(L,i,mem):
    def lua(code,world='Edit',t=30): return L.call('execute_luau',{"studio_id":i,"datamodel_type":world,"code":code},t)
    def pic(world,name,**k):
        t=time.time(); r=L.rpc('tools/call',{"name":"screen_capture","arguments":{"studio_id":i,"datamodel_type":world,"capture_id":name,**k}},40); c=[x for x in r.get('result',{}).get('content',[]) if x.get('type')=='image']
        if not c: return json.dumps(r)[:300]
        b=base64.b64decode(c[0]['data']); p=OUTD+WAY+'-'+name+('.jpg' if b[:2]==b'\xff\xd8' else '.png'); open(p,'wb').write(b); return f'{time.time()-t:.2f}s {len(b)} bytes {p}'
    def edit_answers(t):
        t+=time.time()
        while lua('return 1').strip()!='1' and time.time()<t: time.sleep(.05)
    edit_answers(60); say('the link answers; private MB',mem()); say('edit:',lua(SCENE)); say('true light?',pic('Edit','light',camera_position=[0,220,14],look_at_position=[0,220,-6]),'MB',mem())
    say('phone:',lua(PHONE)[:700]); t=time.time(); say('play:',L.call('start_stop_play',{"studio_id":i,"is_start":True},60)[:200])
    while 'true' not in lua('local p=game.Players:GetPlayers()[1] return p~=nil and p.Character~=nil','Server') and time.time()-t<40: time.sleep(.1)
    say(f'player stands {time.time()-t:.1f}s after the start; MB',mem())
    say('server:',lua('local R=game:GetService("RunService") return {server=R:IsServer(),players=#game.Players:GetPlayers()}','Server'))
    say('client:',lua('local v=workspace.CurrentCamera.ViewportSize return {client=game:GetService("RunService"):IsClient(),view=v.X.."x"..v.Y,touch=game:GetService("UserInputService").TouchEnabled}','Client'))
    say('click:',L.call('user_mouse_input',{"studio_id":i,"datamodel_type":"Client","actions":[{"action":"moveTo","instance_path":"LocalPlayer.PlayerGui.Shop.Buy"},{"action":"mouseButtonClick","mouse_button":"left"}]})[:160]); time.sleep(.3)
    say('the button says:',lua('return game.Players.LocalPlayer.PlayerGui.Shop.Buy.Text','Client'))
    at='local p=game.Players.LocalPlayer.Character:GetPivot().Position return string.format("%.1f %.1f",p.X,p.Z)'; a=lua(at,'Client')
    k=L.call('user_keyboard_input',{"studio_id":i,"datamodel_type":"Client","actions":[{"action":"keyDown","key_code":"W"},{"action":"wait","wait_time_ms":1000},{"action":"keyUp","key_code":"W"}]})[:120]; say('key W 1 s:',k,'| from',a,'to',lua(at,'Client'))
    say('the player\'s screen:',pic('Client','player'),'MB',mem()); say('stop:',L.call('start_stop_play',{"studio_id":i,"is_start":False},40)[:120]); edit_answers(30)
    say('back in edit; phone off:',lua('local s=game:GetService("StudioDeviceSimulatorService") local old=workspace:GetAttribute("OldScale") if old then s:SetScalingModeAsync(Enum.DeviceSimulatorScalingMode[old]) end s:StopSimulationAsync() return s:GetDeviceAsync()')[:200],'MB',mem())
if __name__=='__main__':
    if free()<5: sys.exit('less than 5 GB free: not now')
    name=f'winlink{os.getpid()}'; p=copy('saved.rbxl',name); J=Job(6000,minutes=3); L=Link(J.x); mem=lambda:sum(x[1] for x in J.mem())
    try:
        if WAY=='window': i,pid=J.window(L,p,name); say('window up, on the list, sound off:',sound({pid}))
        else: host=J.empty(L,name); say('empty Studio is ready'); i=json.loads(L.call('open_place',{"studio_id":host,"file_path":p}))['studio_id']; pid=0
        work(L,i,mem)
        if WAY=='window': say('sound still off:',sound({pid}))
        if 'second' in sys.argv:
            n=set(J.pids()); q=copy('saved.rbxl',name+'b'); say('open a second place through it:',L.call('open_place',{"studio_id":i,"file_path":q},40)[:400]); time.sleep(2)
            say('   new processes of ours:',len(set(J.pids())-n),'| list:',[(name+'b' in json.dumps(x),name in json.dumps(x),x.get('headless')) for x in L.studios() if name in json.dumps(x)])
            say('close the first:',L.call('close_place',{"studio_id":i},40)[:200]); time.sleep(3); say('   its process lives:',pid in J.pids(),'| on the list:',[x.get('name') is None for x in L.studios() if x['id']==i])
    finally: J.say('at the end'); J.end(); L.end()
    say('ended')
