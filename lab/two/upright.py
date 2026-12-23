# Studio remembers how the simulated phone is held for ALL Studios of this Windows user (HKCU, rbxEmulationDeviceOrientationMode). When does it write that,
# and does the phone stay upright when the value is put back at once? One Studio with a window, on the desktop nobody sees.
# usage: python -I -X utf8 lab/two/upright.py      4 GB, 1 minute. The value is put back at the end in any case
import sys,os,time,winreg
HERE=os.path.dirname(os.path.abspath(__file__)); sys.path[:0]=[os.path.join(HERE,'..'),os.path.join(HERE,'..','fit')]
import turn,link,flags; from link import *
T=time.time(); KEY,NAME=r'Software\Roblox\RobloxStudio','rbxEmulationDeviceOrientationMode'
def say(*a): print(f'{time.time()-T:6.1f}s',*a,flush=True)
def his():
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER,KEY) as k:
        try: return winreg.QueryValueEx(k,NAME)
        except FileNotFoundError: return None
def back(v):
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER,KEY,0,winreg.KEY_SET_VALUE) as k: winreg.SetValueEx(k,NAME,0,v[1],v[0]) if v else winreg.DeleteValue(k,NAME)
X=flags.exe('fps60+norest'); link.own_folder=lambda:X; first=his(); say('his value',first)
S='local s=game:GetService("StudioDeviceSimulatorService") '; VIEW='local v=workspace.CurrentCamera.ViewportSize return `{v.X}x{v.Y}`'
try:
    with turn.turn(gb=4,minutes=4,who='window'):
        J=Job(6000,minutes=3.5); J.x=X; L=Link(X); name=f'up{os.getpid()}'; p=copy('saved.rbxl',name)
        try:
            i,pid=J.window(L,p,name); lua=lambda c,world='Edit':L.call('execute_luau',{'studio_id':i,'datamodel_type':world,'code':c},30)
            end=time.time()+40
            while lua('return 42').strip()!='42' and time.time()<end: time.sleep(.1)
            say('it says at first',lua(S+'return s:GetOrientationAsync().Name'),'| value',his())
            lua(S+'for _,d in s:GetDeviceListAsync() do if string.find(string.lower(d),"iphone") then s:SetDeviceAsync(d) break end end'); say('a phone chosen | value',his())
            for o in ('LandscapeRight','LandscapeLeft','Portrait'):
                lua(S+f's:SetOrientationAsync(Enum.ScreenOrientation.{o})'); t=time.time(); a=his(); time.sleep(1); say(o,'| value at once',a,'after 1 s',his(),lua(VIEW))
            back(first); say('put back while the phone stands upright | value',his())
            lua(S+'s:SetPixelDensityAsync(110) s:SetResolutionAsync(844,390) game:GetService("StarterGui").ScreenOrientation=Enum.ScreenOrientation.Portrait'); time.sleep(.5); say('size set: Edit',lua(VIEW),'| value',his())
            L.call('start_stop_play',{'studio_id':i,'is_start':True},60); end=time.time()+30
            while 'true' not in lua('return game.Players.LocalPlayer~=nil and workspace.CurrentCamera~=nil and workspace.CurrentCamera.ViewportSize.X>100','Client') and time.time()<end: time.sleep(.1)
            say('in the game',lua(VIEW,'Client'),'| value',his()); end=time.time()+15
            while 'rror' in L.call('start_stop_play',{'studio_id':i,'is_start':False},40)[:60] and time.time()<end: time.sleep(.3)
            say('game over: Edit',lua(VIEW),'| value',his())
        finally: J.end(); L.end(); time.sleep(.5); os.remove(p)
        time.sleep(1); say('Studio ended | value',his())
finally:
    if his()!=first: back(first); say('put back at the end:',his())
