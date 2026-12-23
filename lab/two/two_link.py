# Try 1, the whole road: two players, no plugin, no port of our own, no other tool. A silent Studio with a window on a desktop nobody sees starts the test, asked through Studio's own link.
# The job travels inside the place as two scripts. The server's script leads: server, client 1, client 2, a click and a key for each, a picture of each, then EndTest hands the answer back.
# It passes (exit 0) only when the server and every player carry this test's own number, and each click and each key arrived once and did its work.
# Outside only reacts: a line in the server's own log says "click here", posted as window messages; the pictures lie in Roblox's capture folder under each copy's process number.
# It refuses while anybody else has a Studio open: all tests with players on a PC share ONE file, server.rbxl; two that start within seconds load each other's place (lab 24).
# usage: two_link.py [players]      needs 11 GB free for two
import sys,os,json,time,subprocess,re,random,glob,threading
sys.path.insert(0,os.path.join(os.path.dirname(os.path.abspath(__file__)),'..'))
from link import *
N=int(sys.argv[1]) if len(sys.argv)>1 else 2; LOT=random.randint(1000,9999); T=time.time(); D=raw.OUT+'two/'; os.makedirs(D,exist_ok=True); CAP=os.path.expandvars('%LOCALAPPDATA%/Roblox/tmp-capture-storage/')
def say(*a): print(f'{time.time()-T:6.1f}s',*a,flush=True)
class PE(ctypes.Structure): _fields_=[('s',w.DWORD),('u',w.DWORD),('pid',w.DWORD),('h',ctypes.c_size_t),('m',w.DWORD),('t',w.DWORD),('pp',w.DWORD),('pc',w.LONG),('f',w.DWORD),('exe',ctypes.c_wchar*260)]
K.CreateToolhelp32Snapshot.restype=w.HANDLE; K.Process32FirstW.argtypes=K.Process32NextW.argtypes=[w.HANDLE,ctypes.c_void_p]
def studios():
    h=K.CreateToolhelp32Snapshot(2,0); e=PE(); e.s=ctypes.sizeof(e); r={}; ok=K.Process32FirstW(h,ctypes.byref(e))
    while ok:
        if e.exe.lower()=='robloxstudiobeta.exe': r[e.pid]=e.pp
        ok=K.Process32NextW(h,ctypes.byref(e))
    K.CloseHandle(h); return r
def ours(): return {p for p in J.pids() if exe_of(p)=='robloxstudiobeta.exe'}      # the copies of a test are children of our Studio, so they are in its job object
def private(pid):
    h=K.OpenProcess(0x1010,False,pid); m=PMC(); m.cb=ctypes.sizeof(m); ok=h and PS.GetProcessMemoryInfo(h,ctypes.byref(m),m.cb); K.CloseHandle(h); return round(m.priv/2**20) if ok else 0
EW=ctypes.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM); ED=ctypes.WINFUNCTYPE(w.BOOL,w.LPWSTR,w.LPARAM)
U.EnumDesktopsW.argtypes=[w.HANDLE,ED,w.LPARAM]; U.OpenDesktopW.restype=w.HANDLE; U.OpenDesktopW.argtypes=[w.LPCWSTR,w.DWORD,w.BOOL,w.DWORD]; U.CloseDesktop.argtypes=[w.HANDLE]
U.EnumDesktopWindows.argtypes=[w.HANDLE,EW,w.LPARAM]; U.EnumChildWindows.argtypes=[w.HWND,EW,w.LPARAM]; U.GetWindowThreadProcessId.argtypes=[w.HWND,ctypes.POINTER(w.DWORD)]; U.GetWindowRect.argtypes=[w.HWND,ctypes.POINTER(w.RECT)]
U.IsWindowVisible.argtypes=[w.HWND]; U.SetThreadDesktop.argtypes=[w.HANDLE]; U.PostMessageW.argtypes=[w.HWND,w.UINT,w.WPARAM,w.LPARAM]
def rect(h): r=w.RECT(); U.GetWindowRect(h,ctypes.byref(r)); return r.left,r.top,r.right-r.left,r.bottom-r.top
def views(pid,W,H):
    "the desktop and the child windows of this process that are exactly as big as the player's view, the innermost last"
    names=[]; out=[]; desk=None; U.EnumDesktopsW(U.GetProcessWindowStation(),ED(lambda n,l:(names.append(n),True)[1]),0)
    for d in names:
        hd=U.OpenDesktopW(d,0,False,0x1FF)
        if not hd: continue
        def top(h,l):
            p=w.DWORD(); U.GetWindowThreadProcessId(h,ctypes.byref(p))
            if p.value==pid: U.EnumChildWindows(h,EW(lambda c,l:(out.append(c) if U.IsWindowVisible(c) and rect(c)[2:]==(W,H) else None,True)[1]),0)
            return True
        n=len(out); U.EnumDesktopWindows(hd,EW(top),0); U.CloseDesktop(hd); desk=d if len(out)>n else desk
    return desk,out
def send(desk,h,messages):
    "window messages only reach windows of the desktop the sending thread stands on, so a thread goes there. messages: (message, wParam, lParam, seconds to wait after it)"
    res=[]
    def run():
        hd=U.OpenDesktopW(desk,0,False,0x1FF); ok=U.SetThreadDesktop(hd)
        for m,a,b,wait in messages: ok=U.PostMessageW(h,m,a,b) and ok; time.sleep(wait)
        res.append(bool(ok))
    t=threading.Thread(target=run); t.start(); t.join(8); return res==[True]
def click(desk,h,x,y): return send(desk,h,[(0x200,0,(y<<16)|x,.05),(0x201,1,(y<<16)|x,.05),(0x202,0,(y<<16)|x,.05)])
def key(desk,h,vk,scan,sec): return send(desk,h,[(0x100,vk,1|scan<<16,sec),(0x101,vk,1|scan<<16|0xC0000000,.05)])
def pictures(): return [f for f in glob.glob(CAP+'wob-*')]
def of(pid): return sorted((f for f in pictures() if re.fullmatch(rf'wob-{pid}\d{{6}}',os.path.basename(f))),key=os.path.getmtime)
SERVER='''local STS=game:GetService("StudioTestService") local P=game:GetService("Players") local RS=game:GetService("ReplicatedStorage")
local t0=os.clock() local rf=Instance.new("RemoteFunction") rf.Name="KitStep" rf.Parent=RS local hit=Instance.new("RemoteEvent") hit.Name="KitHit" hit.Parent=RS local hits={}
hit.OnServerEvent:Connect(function(p,n) hits[p.Name]=n end) local a=STS:GetTestArgs() local out={t={},lot=a.lot,baked=@LOT@}
local function mark(k) out.t[k]=math.floor((os.clock()-t0)*100)/100 end
local function tell(...) print("KIT|"..a.lot.."|"..DateTime.now().UnixTimestampMillis.."|"..table.concat({...},"|")) end
while #P:GetPlayers()<a.players do task.wait() end mark("players") local ps=P:GetPlayers() table.sort(ps,function(x,y) return x.Name<y.Name end)
for _,p in ps do if not p.Character then p.CharacterAdded:Wait() end end mark("characters")
local function ask(k,what) local r,d task.spawn(function() r=rf:InvokeClient(ps[k],what) d=true end) local e=os.clock()+40 while not d and os.clock()<e do task.wait() end return d and r or "no answer" end
ps[1]:SetAttribute("Cap",a.lot) out.server={isServer=game:GetService("RunService"):IsServer(),n=#ps} out.client={} out.hello={} out.shot={}
for k=1,#ps do out.hello[k]=ask(k,"hello") tell("hello",k) mark("hello"..k) end
for k=1,#ps do out.client[k]=ask(k,"cap") mark("client"..k) end
for k=1,#ps do for try=1,4 do local at=ask(k,"where") tell("click",k,at.x,at.y,at.w,at.h) local e=os.clock()+1.5 while not hits[ps[k].Name] and os.clock()<e do task.wait() end if hits[ps[k].Name] then break end end mark("click"..k) end out.hits=hits out.walked={}
for k=1,#ps do local a=ask(k,"pos") local at=ask(k,"where") tell("key",k,at.w,at.h) task.wait(2) local b=ask(k,"pos") out.walked[k]=typeof(a)=="Vector3" and typeof(b)=="Vector3" and math.floor((b-a).Magnitude*10)/10 or "?" mark("key"..k) end
out.came={} for k=1,#ps do out.came[k]=ask(k,"came") out.shot[k]=ask(k,"shot") mark("shot"..k) end STS:EndTest(out)'''
CLIENT='''local P=game:GetService("Players") local RS=game:GetService("ReplicatedStorage") local me=P.LocalPlayer local t0=os.clock() local cam=workspace.CurrentCamera
local rf=RS:WaitForChild("KitStep") local hit=RS:WaitForChild("KitHit") local g=Instance.new("ScreenGui") g.IgnoreGuiInset=true g.ResetOnSpawn=false g.Parent=me:WaitForChild("PlayerGui")
local b=Instance.new("TextButton") b.Size=UDim2.fromOffset(300,70) b.Position=me.Name:sub(-1)=="1" and UDim2.new(0,40,1,-120) or UDim2.new(1,-340,0,90) b.TextScaled=true b.BackgroundColor3=me.Name:sub(-1)=="1" and Color3.fromRGB(200,60,60) or Color3.fromRGB(60,90,200) b.TextColor3=Color3.new(1,1,1) b.Text=me.Name b.Parent=g
local n=0 b.Activated:Connect(function() n+=1 b.Text=me.Name.." clicked "..n hit:FireServer(n) end)
local came={click=0,key=0} game:GetService("UserInputService").InputBegan:Connect(function(i) if i.UserInputType==Enum.UserInputType.MouseButton1 then came.click+=1 elseif i.KeyCode==Enum.KeyCode.W then came.key+=1 end end)      -- sees what arrived, whatever the game does with it
local function picture() local r local t=os.clock() game:GetService("CaptureService"):TakeScreenshotCaptureAsync(function(x) r=x end,{UICaptureMode=Enum.UICaptureMode.All}) while r==nil and os.clock()-t<10 do task.wait() end return {res=tostring(r),took=math.floor((os.clock()-t)*100)/100} end
rf.OnClientInvoke=function(what)
 local v repeat task.wait() v=cam.ViewportSize until v.X>100 and v.Y>100 or os.clock()-t0>30      -- a fresh copy has a view of 1 x 1 for some seconds
 if what=="came" then return came end
 if what=="hello" then return {lot=@LOT@,view=v.X.."x"..v.Y,viewAfter=math.floor((os.clock()-t0)*100)/100,pic=picture()} end
 if what=="cap" then local r={me=me.Name,client=game:GetService("RunService"):IsClient()} for _,p in P:GetPlayers() do if p.Name:sub(-1)=="1" then r.sees=p.Name r.cap=p:GetAttribute("Cap") r.char=p.Character~=nil end end b.Text=me.Name.." sees cap "..tostring(r.cap) return r end
 if what=="pos" then return me.Character and me.Character:GetPivot().Position end
 if what=="where" then      -- AbsolutePosition counts from below the top bar; without the inset (58 points) every click lands too high
  local c=b.AbsolutePosition+b.AbsoluteSize/2+(game:GetService("GuiService"):GetGuiInset()) return {x=math.floor(c.X),y=math.floor(c.Y),w=v.X,h=v.Y} end
 return picture() end'''
def wrong(d):
    "what is not as it must be in the answer; an empty list = all right"
    if not d: return ['no answer']
    d=json.loads(d); r=d['r']
    if not d['ok']: return ['Studio refused the test: '+str(r)[:300]]
    bad=[] if r['lot']==r['baked']==LOT else ['the server is of another test']
    for k in range(N):
        h,c,s=r['hello'][k],r['came'][k],r['walked'][k]; p=f'player {k+1}'
        if not isinstance(h,dict) or h['lot']!=LOT: bad.append(p+' is of another test, or silent')
        if (r['hits'] or {}).get(f'Player{k+1}')!=1 or c!={'click':1,'key':1}: bad.append(f'{p}: the button counted {(r["hits"] or {}).get(f"Player{k+1}")}, arrived {c}')
        if not isinstance(s,(int,float)) or s<5: bad.append(f'{p} walked {s} studs')
    return bad
if studios(): sys.exit('somebody has a Studio open: not now')
if free()<(11 if N>1 else 8.5): sys.exit('too little memory: not now')
sr=os.path.expandvars('%LOCALAPPDATA%/Roblox/server.rbxl'); bak=D+'server.keep'      # the owner's own file: put aside, given back (F99); also when an earlier run was killed in between
if os.path.exists(bak): shutil.copy2(bak,sr); os.remove(bak)
if os.path.exists(sr): shutil.copy2(sr,bak)
name=f'twolink{os.getpid()}'; p=copy('saved.rbxl',name); J=Job(12500,minutes=3); L=Link(J.x); others=set(studios()); low=[free()]; top=[0]; who={}; mine=set(); old=set(pictures())
try:
    i,edit=J.window(L,p,name); say('window up, on the list, its sound off:',sound({edit})[edit])
    def lua(code,t=30): return L.call('execute_luau',{"studio_id":i,"datamodel_type":"Edit","code":code},t)
    while lua('return 1').strip()!='1': time.sleep(.05)
    say('the link answers; scripts in:',lua('local s=Instance.new("Script") s.Source=[==['+SERVER.replace('@LOT@',str(LOT))+']==] s.Parent=game:GetService("ServerScriptService") local S=game:GetService("StarterPlayer"):WaitForChild("StarterPlayerScripts") local q=Instance.new("LocalScript") q.Name="RbxCharacterSounds" q.Source="" q.Parent=S local c=Instance.new("LocalScript") c.Source=[==['+CLIENT.replace('@LOT@',str(LOT))+']==] c.Parent=S return "ok"')[:200])
    logs0=set(glob.glob(raw.LOGS+r'\*.log')); t1=time.time()
    say('test:',lua('task.spawn(function() local ok,r=pcall(function() return game:GetService("StudioTestService"):ExecuteMultiplayerTestAsync(%d,{players=%d,lot=%d}) end) workspace:SetAttribute("KitOut",game:GetService("HttpService"):JSONEncode({ok=ok,r=ok and r or tostring(r)})) end) return "started"'%(N,N,LOT))[:300])
    pos={}; seen={}; tries={}; done=None; m=0
    while time.time()-t1<75 and not done:
        now=ours(); mine|=now
        for x in now-set(seen): seen[x]=round(time.time()-t1,1); say('process',len(seen),'after',seen[x],'s')
        for f in set(glob.glob(raw.LOGS+r'\*.log'))-logs0:
            try:
                with open(f,'rb') as h: h.seek(pos.get(f,0)); b=h.read()
            except OSError: continue
            cut=b.rfind(b'\n')+1; pos[f]=pos.get(f,0)+cut
            for l in re.findall(rb'KIT\|%d\|(\d+)\|([^\r\n]*)'%LOT,b[:cut]):
                late=round(time.time()*1000-int(l[0])); a=l[1].decode().split('|')
                if a[0]=='hello':
                    new=[x for x in mine-{edit} if x not in who.values() and of(x)]; who[int(a[1])]=new[0] if len(new)==1 else None; say('hello of player',a[1],'read',late,'ms after it was said; its process known by its picture:',len(new)==1,'| sound off:',sound(ours()))
                if a[0]=='click':
                    k,x,y,W,H=map(int,a[1:]); desk,v=views(who.get(k) or 0,W,H); tries[k]=tries.get(k,0)+1
                    ok=bool(v) and click(desk,v[-tries[k]%len(v)],x,y); say('click for player',k,'at',(x,y),'of',(W,H),'try',tries[k],'line read after',late,'ms; windows of that size:',len(v),'sent:',ok)
                if a[0]=='key':
                    k,W,H=map(int,a[1:]); desk,v=views(who.get(k) or 0,W,H); say('key W, 1 s, for player',k,'sent:',bool(v) and key(desk,v[-1],0x57,0x11,1))
        m+=1
        if m%10==0: top.append(sum(private(x) for x in now)); low.append(free())
        if m%5==0:
            r=lua('return workspace:GetAttribute("KitOut") or "not yet"')
            if 'not yet' not in r: done=r
        time.sleep(.03)
    say(f'ANSWER {time.time()-t1:.1f}s after the start of the test:',(done or 'none')[:1500])
    for k,x in who.items():
        for n,f in enumerate(of(x) if x else []): shutil.copy(f,D+f'player{k}-{n}.png'); say('picture',k,n,os.path.getsize(f),'bytes')
    e=time.time()
    while ours()-{edit} and time.time()-e<15: time.sleep(.1)
    say(f'the test\'s copies are gone {time.time()-e:.1f}s after the answer:',not ours()-{edit})
finally:
    J.say('at the end'); J.end(); time.sleep(1)
    for f in set(pictures())-old:
        if any(re.fullmatch(rf'wob-{x}\d{{6}}',os.path.basename(f)) for x in mine): os.remove(f)      # only the pictures of our own copies
    if os.path.exists(bak): shutil.copy2(bak,sr); os.remove(bak)
    L.end(); bad=wrong(locals().get('done')); say('ALL RIGHT' if not bad else 'WRONG: '+'; '.join(bad)); say('ours left:',len(set(studios())-others),'| lowest free GB',round(min(low),1),'| highest private MB of all ours',max(top)); sys.exit(1 if bad else 0)
