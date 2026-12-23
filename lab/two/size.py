# Is a simulated phone exactly as big as asked when Studio's window is big enough? One Studio with a window, on the desktop nobody sees.
# For each size of the window and of the phone: what Edit says, what the game says, how big the picture is. Also: which settings of this Windows user has it changed?
# usage: python -I -X utf8 lab/two/size.py [2400x1500 ...]      the sizes of the window to try after its own; 4 GB, 2 minutes
import sys,os,json,time,base64,io,threading,hashlib,re,winreg,glob
from PIL import Image
HERE=os.path.dirname(os.path.abspath(__file__)); sys.path[:0]=[os.path.join(HERE,'..'),os.path.join(HERE,'..','fit')]
import turn,link,flags; from link import *
T=time.time(); WINDOWS=[tuple(map(int,a.split('x'))) for a in sys.argv[1:]] or [(2400,1500)]; PHONES=[(844,390),(390,844),(1180,820)]
def say(*a): print(f'{time.time()-T:6.1f}s',*a,flush=True)
U=ctypes.WinDLL('user32',use_last_error=True); EW=ctypes.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
U.EnumDesktopWindows.argtypes=[w.HANDLE,EW,w.LPARAM]; U.GetWindowThreadProcessId.argtypes=[w.HWND,ctypes.POINTER(w.DWORD)]; U.GetWindowRect.argtypes=[w.HWND,ctypes.POINTER(w.RECT)]; U.IsWindowVisible.argtypes=[w.HWND]; U.IsZoomed.argtypes=[w.HWND]
U.SetThreadDesktop.argtypes=[w.HANDLE]; U.SetWindowPos.argtypes=[w.HWND,w.HWND]+[ctypes.c_int]*4+[w.UINT]; U.ShowWindow.argtypes=[w.HWND,ctypes.c_int]
def tops(pid):
    "the visible windows of this process on our desktop, the biggest first"
    r=[]
    def one(h,_):
        p=w.DWORD(); U.GetWindowThreadProcessId(h,ctypes.byref(p))
        if p.value==pid and U.IsWindowVisible(h): q=w.RECT(); U.GetWindowRect(h,ctypes.byref(q)); r.append((q.right-q.left,q.bottom-q.top,h,bool(U.IsZoomed(h))))
        return True
    U.EnumDesktopWindows(raw.DESK,EW(one),0); return sorted(r,reverse=True,key=lambda x:x[0]*x[1])
def grow(h,size,said):
    said.append(('desktop',bool(U.SetThreadDesktop(raw.DESK)))); said.append(('shown',bool(U.ShowWindow(h,4)))); said.append(('set',bool(U.SetWindowPos(h,None,0,0,*size,0x4|0x10|0x400)),ctypes.get_last_error()))      # no z-order, no activation, no question to the window
def settings():
    "a fingerprint of each setting of this Windows user that Studio may write; no value is ever shown"
    r={}
    def walk(path):
        try: k=winreg.OpenKey(winreg.HKEY_CURRENT_USER,path)
        except OSError: return
        n,m,_=winreg.QueryInfoKey(k)
        for i in range(m): v=winreg.EnumValue(k,i); r[path+'\\'+v[0]]=hashlib.sha1(repr(v[1]).encode()).hexdigest()
        for i in range(n): walk(path+'\\'+winreg.EnumKey(k,i))
    walk(r'Software\Roblox'); walk(r'Software\ROBLOX Corporation')
    for f in glob.glob(os.environ['LOCALAPPDATA']+r'\Roblox\Global*Settings*.xml'): r[os.path.basename(f)]=hashlib.sha1(open(f,'rb').read()).hexdigest()
    return r
SET='''local W,H=%d,%d local s,pick=game:GetService("StudioDeviceSimulatorService"),nil
for _,d in s:GetDeviceListAsync() do pick=pick or string.find(string.lower(d),"iphone") and d end s:SetDeviceAsync(pick)
s:SetOrientationAsync(if W<H then Enum.ScreenOrientation.Portrait else Enum.ScreenOrientation.LandscapeRight) s:SetResolutionAsync(math.max(W,H),math.min(W,H))
game:GetService("StarterGui").ScreenOrientation=if W<H then Enum.ScreenOrientation.Portrait else Enum.ScreenOrientation.LandscapeSensor      -- else the game turns an upright phone
local t=os.clock() local v repeat task.wait() v=workspace.CurrentCamera.ViewportSize until (v-Vector2.new(W,H)).Magnitude<4 or os.clock()-t>5
return `{v.X}x{v.Y} after {math.floor((os.clock()-t)*100)/100} s; resolution {s:GetResolutionAsync()}, density {s:GetPixelDensityAsync()}, scaling {s:GetScalingModeAsync().Name}`'''
X=flags.exe('fps60+norest+q21') if 'q21' in flags.SETS else flags.exe('fps60+norest'); link.own_folder=lambda:X; before=settings()
with turn.turn(gb=4,minutes=5,who='window'):
    J=Job(6000,minutes=4.5); J.x=X; L=Link(X); name=f'size{os.getpid()}'; p=copy('saved.rbxl',name)
    try:
        i,pid=J.window(L,p,name); lua=lambda c,world='Edit':L.call('execute_luau',{'studio_id':i,'datamodel_type':world,'code':c},30)
        end=time.time()+40
        while lua('return 42').strip()!='42' and time.time()<end: time.sleep(.1)
        def pic(world):
            r=L.rpc('tools/call',{'name':'screen_capture','arguments':{'studio_id':i,'datamodel_type':world,'capture_id':'x'}},40); c=[x for x in r.get('result',{}).get('content',[]) if x.get('type')=='image']
            return 'x'.join(map(str,Image.open(io.BytesIO(base64.b64decode(c[0]['data']))).size)) if c else json.dumps(r)[:200]
        VIEW='local v=workspace.CurrentCamera.ViewportSize return `{v.X}x{v.Y}`'
        say('its windows',[x[:2]+x[3:] for x in tops(pid)][:4],'Edit sees',lua(VIEW))
        for size in [None]+WINDOWS:
            if size:
                h=tops(pid)[0][2]; said=[]; t=threading.Thread(target=grow,args=(h,size,said)); t.start(); t.join(10); time.sleep(1); say('WINDOW',size,said,'is now',[x[:2]+x[3:] for x in tops(pid)][:2])
            for W,H in PHONES:
                a=lua(SET%(W,H)); b=pic('Edit'); L.call('start_stop_play',{'studio_id':i,'is_start':True},60); end=time.time()+30
                while 'true' not in lua('return game.Players.LocalPlayer~=nil and workspace.CurrentCamera~=nil and workspace.CurrentCamera.ViewportSize.X>100','Client') and time.time()<end: time.sleep(.1)
                say(f'asked {W}x{H}: edit',a,'picture',b,'| GAME',lua(VIEW,'Client'),'picture',pic('Client')); end=time.time()+15
                while 'rror' in L.call('start_stop_play',{'studio_id':i,'is_start':False},40)[:60] and time.time()<end: time.sleep(.3)
                while lua('return 42').strip()!='42' and time.time()<end: time.sleep(.1)
    finally: J.end(); L.end(); time.sleep(.5); os.remove(p)
after=settings(); say('settings changed meanwhile, by any Studio of this PC:',sorted({re.sub(r'\d{4,}','#',k) for k in {*before,*after} if before.get(k)!=after.get(k)}) or 'none')
