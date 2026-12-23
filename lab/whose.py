# Whose copy of a module does an agent's code see in the running game? Code sent through the link runs with a plugin's rights; is `require` there the game's own table?
# And: can the link make a real Script while the game runs, so that the agent's code runs as the game's? usage: whose.py. About 25 s, 2 GB (a second empty Studio proves the count rule).
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from link import *
from turn import turn
PUT=r'''
local function put(class,parent,name,src) local s=Instance.new(class) s.Name=name s.Source=src s.Parent=parent end
put("ModuleScript",game.ReplicatedStorage,"State","return {n=0,who='fresh'}")
put("Script",game.ServerScriptService,"Main","local S=require(game.ReplicatedStorage.State) S.who='the server game' _G.mark='server _G' while true do S.n+=1 task.wait(.1) end")
put("LocalScript",game:GetService("StarterPlayer").StarterPlayerScripts,"Hud","local S=require(game.ReplicatedStorage.State) S.who='the client game' _G.mark='client _G' while true do S.n+=1 task.wait(.1) end")
return "put"'''
ASK='local S=require(game.ReplicatedStorage.State) return S.who.." n="..S.n.." _G="..tostring(_G.mark)'
def made(kind,home): return r'''
local s=Instance.new("%s") s.Name="KitPart"
s.Source=[==[local ok,r=pcall(function() %s end) script:SetAttribute("got",tostring(r))]==]
local t0=os.clock() s.Parent=%s
while s:GetAttribute("got")==nil and os.clock()-t0<3 do task.wait() end
return tostring(s:GetAttribute("got")).." after "..math.floor((os.clock()-t0)*1000).." ms"''' % (kind,ASK,home)
if __name__=='__main__':
  with turn(gb=1.7,minutes=3,who='whose'):
    J=Job(4000,minutes=3); L=Link(J.x); T=time.time()
    def say(*a): print(f'{time.time()-T:5.1f}s',*a,flush=True)
    try:
        host=J.empty(L,'whose'); i=json.loads(L.call('open_place',{"studio_id":host,"file_path":copy('saved.rbxl','whose')}))['studio_id']
        def lua(code,world='Edit'): return L.call('execute_luau',{"studio_id":i,"datamodel_type":world,"code":code},30)
        while 'is not connected' in lua('return 1') and time.time()-T<60: time.sleep(.03)
        try: 1/0; J.empty(L,'whose2'); say('a second Studio beside one that holds a place: found, the count rule holds')
        except ZeroDivisionError: pass
        except OSError as e: say('SECOND STUDIO REFUSED:',e)
        say(lua(PUT)); L.call('start_stop_play',{"studio_id":i,"is_start":True})
        while 'true' not in lua('local p=game.Players:GetPlayers()[1] return p~=nil and p.Character~=nil','Server') and time.time()-T<90: time.sleep(.05)
        time.sleep(1)
        say('server, through the link :',lua(ASK,'Server')); say('client, through the link :',lua(ASK,'Client'))
        say('server, a Script made now:',lua(made('Script','game.ServerScriptService'),'Server'))
        say('client, a LocalScript    :',lua(made('LocalScript','game.Players.LocalPlayer.PlayerScripts'),'Client'))
        say('server, once more, link  :',lua(ASK,'Server'))
        say('rights of the made Script:',lua(made('Script','game.ServerScriptService').replace(ASK,'return pcall(function() return game:GetService("CoreGui"):GetChildren() end)'),'Server'))
        say('an error in it says      :',lua(made('Script','game.ServerScriptService').replace(ASK,'local a=1\\nlocal b=nil+1 return b'),'Server'))
        J.say('at the end')
    finally: J.end(); L.end(); say('ended')
