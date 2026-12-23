# Scripts put into the place before the game starts: when does each kind run, against the first answer of the link? What fits into one line of the log?
# usage: inject.py [small|big] [runs]
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from probe import *; from line import Clock
kind = (sys.argv[1:] + ['small'])[0]; runs = int((sys.argv[2:] + ['3'])[0])
PUT = r'''
local function put(class, parent, name, src, ctx) local s = Instance.new(class) s.Name = name s.Source = src if ctx then s.RunContext = ctx end s.Parent = parent end
local SRV = [[print("KIT|"..script.Name.." runs, players "..#game.Players:GetPlayers().." clock "..time())
game.Players.PlayerAdded:Connect(function(p) print("KIT|server: PlayerAdded") p.CharacterAdded:Connect(function(c) print("KIT|server: CharacterAdded") p.CharacterAppearanceLoaded:Wait() print("KIT|server: appearance loaded") end) end)]]
local CLI = [[print("KIT|"..script.Name.." runs, loaded "..tostring(game:IsLoaded()).." character "..tostring(game.Players.LocalPlayer.Character ~= nil).." workspace "..#workspace:GetDescendants())
if not game:IsLoaded() then game.Loaded:Wait() print("KIT|"..script.Name.." sees Loaded, workspace "..#workspace:GetDescendants()) end
local p = game.Players.LocalPlayer if not p.Character then p.CharacterAdded:Wait() end print("KIT|"..script.Name.." has the character")]]
put("Script", game.ServerScriptService, "S-ServerScriptService", SRV)
put("Script", workspace, "S-Workspace", [[print("KIT|"..script.Name.." runs")]])
put("LocalScript", game.ReplicatedFirst, "C-ReplicatedFirst", CLI)
put("LocalScript", game:GetService("StarterPlayer").StarterPlayerScripts, "C-StarterPlayerScripts", CLI)
put("Script", game.ReplicatedStorage, "C-RunContext", CLI, Enum.RunContext.Client)
put("Script", game.ServerScriptService, "S-long", [[for _, n in {1000, 10000, 100000, 1000000} do print("KITLONG|"..n.."|"..string.rep("x", n).."|END") end print("KIT|two\nlines \0zero é ✓ |END")]])
return "put"'''
with turn(gb=1.8, minutes=2, who='short'), Warm('inject', minutes=3) as S:
    L = S.L; C = Clock(S); time.sleep(.5)
    for k in range(runs):
        i = json.loads(L.fly('open_place', studio_id=S.host, file_path=S.copy(kind)).wait())['studio_id']
        while L.lua(i, 'return 42').wait().strip() != '42': pass
        print(L.lua(i, PUT).wait()); n0 = len(C.ev); pos = os.path.getsize(S.log)
        a = C.at('ASK play'); y = L.fly('start_stop_play', studio_id=i, is_start=True); d = set()
        while len(d) < 2:
            for wd in ('Server', 'Client'):
                if wd not in d and L.lua(i, 'return 42', wd).wait().strip() == '42': d.add(wd); C.at(f'{wd} ANSWERS THE LINK')
        y.wait(); C.at('start_stop_play SAID', y.t1); time.sleep(.5 if kind == 'small' else 3)
        print(f'--- {kind} run {k}'); [print(f'{(t - a) * 1000:6.0f} {x[:230]}') for t, x in sorted(C.all()[n0:], key=lambda e: e[0]) if 'KIT|' in x or 'LOG' not in x]
        b = open(S.log, 'rb').read()[pos:]
        print('long lines whole:', [(m[1].decode(), len(m[2])) for m in re.finditer(rb'KITLONG\|(\d+)\|(x*)(\|END)?', b)], 'special:', [b[m.start():m.start() + 60] for m in re.finditer(rb'KIT\|two', b)][:2], flush=True)
        L.fly('close_place', studio_id=i).wait()
clean()
