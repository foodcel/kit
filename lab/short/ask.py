# Small questions about the truth, all in one Studio: what rights has code in the link and code in the place, who shares the game's modules,
# is a line of the log ever lost in a flood, what ends code that never yields? usage: ask.py [names of questions]
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import job
from job import *
RIGHTS = r'''local r = {} local function try(n, f) local ok, e = pcall(f) r[n] = ok and tostring(e) or "NO: " .. string.sub(tostring(e), 1, 90) end
try("source", function() local s = game:GetService("ServerScriptService"):FindFirstChildWhichIsA("LuaSourceContainer", true) return s and #s.Source or "none there" end)
try("write source", function() local s = Instance.new("Script") s.Source = "x" return "yes" end)
try("coregui", function() return #game:GetService("CoreGui"):GetChildren() end) try("loadstring", function() return loadstring("return 5")() end)
try("settings", function() return settings().Rendering.QualityLevel end) try("timeout", function() return game:GetService("ScriptContext"):SetTimeout(3) end)
try("stats", function() return game:GetService("Stats"):GetTotalMemoryUsageMb() > 0 end) try("http", function() return game:GetService("HttpService").HttpEnabled end)
try("clone all", function() return #game:GetDescendants() end) try("G", function() return tostring(_G.mark) end)'''
MODULE = 'require(game.ReplicatedStorage.State).n'
Q = {
 'rights': ("--@ edit\nlocal m = Instance.new('ModuleScript') m.Name = 'State' m.Source = 'return {n = 0}' m.Parent = game.ReplicatedStorage local s = Instance.new('Script') s.Name = 'Game' s.Source = 'require(game.ReplicatedStorage.State).n = 77 _G.mark = \"game\"' s.Parent = game.ServerScriptService\n" + RIGHTS + " return r\n--@ server\n" + RIGHTS + f" return r, {MODULE}\n--@ client\n" + RIGHTS + " return r\n", f"return game:GetService('HttpService'):JSONEncode((function() {RIGHTS} r.module = {MODULE} return r end)())"),
 'order': ('--@ edit\nworkspace:SetAttribute("log", "e")\n--@ server\nworkspace:SetAttribute("log", workspace:GetAttribute("log") .. "s1") return 1\n--@ client\nlocal t = os.clock() while workspace:GetAttribute("log") ~= "es1" and os.clock() - t < 3 do task.wait() end return workspace:GetAttribute("log")\n--@ server\nworkspace:SetAttribute("log", workspace:GetAttribute("log") .. "s2") return workspace:GetAttribute("log")\n--@ wait 0.5\n--@ client\nreturn workspace:GetAttribute("log")\n', None),
 'errors': ('--@ server\nlocal a = 1\nlocal b = nil\nreturn b.c\n', None), 'errors2': ('--@ client\nlocal function deep()\n  error("from deep")\nend\ndeep()\n', None),
 'errors3': ('--@ edit\nlocal x = 1\nworkspace.Nope.Size = 3\n', None), 'spelling': ('--@ edit\nreturn 1\n--@ server\nlocal x = = 2\n', None), 'spelling2': ('--@ edit\nlocal x = (\n--@ server\nreturn 2\n', None),
 'values': ('--@ server\nreturn nil, false, 1/0, 0/0, 0.1, 2^53, "é\\0\\n|%25", "\\255\\254", {1, 2, {a = {b = 1}}}, Vector3.new(1, 2, 3), workspace, {}, Enum.Material.Grass, nil\n', None),
 'long': ('--@ server\nreturn string.rep("0123456789|é%", 30000)\n', None),
 'megabyte': ('--@ server\nreturn string.rep("0123456789|é%", 72000)\n--@ client\nreturn string.rep("0123456789|é%", 72000)\n', None),
 'limit': ('--@ server max=2s\ntask.wait(60) return 1\n', None), 'until': ('--@ server until workspace:GetAttribute("n") == 3\nreturn workspace:GetAttribute("n")\n'.replace('until', 'max=2s until'), None),
 # three noisy scripts, two on the server and one on the client, 200 letters a line, all the time; 40 answers of 5,000 letters between them
 'flood': ('--@ edit\nlocal src = "local me = script.Name for k = 1, 400 do for i = 1, 100 do print(\'flood \' .. me .. k .. \' \' .. i .. string.rep(\'y\', 200)) end task.wait() end"\nfor n, ctx in {"Server", "Server", "Client"} do local s = Instance.new("Script") s.Name = "Noise" .. n s.Source = src s.RunContext = Enum.RunContext[ctx] s.Parent = game.ReplicatedStorage end\n' + ''.join(f'--@ server\nreturn {k}, string.rep("z", 5000)\n--@ client\nreturn {k}, string.rep("w", 5000)\n' for k in range(20)), None),
 'same line': ('--@ server\nfor _ = 1, 10000 do print("the same") end return "a"\n--@ server\nfor _ = 1, 10000 do print("the same") end return "b"\n', None),
 # the game's own scripts against the planted ones: who is first? a loader that takes every module it finds; a look through the whole game
 'game': ('--@ edit\nlocal s = Instance.new("Script") s.Name = "Loader" s.Source = [[_G.clock = time() _G.first = _G.kit == nil local n = 0 for _, r in {game.ReplicatedStorage, game.ServerScriptService, workspace} do for _, m in r:GetDescendants() do if m:IsA("ModuleScript") then require(m).Init() n += 1 end end end _G.loaded = n]] s.Parent = game.ServerScriptService\nlocal m = Instance.new("ModuleScript") m.Name = "Own" m.Source = "return {Init = function() end}" m.Parent = game.ReplicatedStorage\n--@ server now\n_G.kit = true return time(), _G.clock, _G.first, _G.loaded, #game.Players:GetPlayers()\n--@ server\nreturn time(), _G.loaded, #game.ReplicatedStorage:GetChildren(), #game.ServerScriptService:GetChildren()\n', None),
 'nobody': ('--@ edit\ngame.Players.CharacterAutoLoads = false\n--@ server\nreturn time(), #game.Players:GetPlayers(), game.Players:GetPlayers()[1].Character\n--@ client\nreturn game.Players.LocalPlayer.Character\n', None),
 'late script': ('--@ server\nreturn 1\n--@ wait 1\n', """local s = Instance.new("Script") s.Name = "Late" s.Source = 'workspace:SetAttribute("late", "runs, server " .. tostring(game:GetService("RunService"):IsServer()))' s.RunContext = Enum.RunContext[game:GetService("RunService"):IsServer() and "Server" or "Client"] s.Parent = workspace task.wait(.3) return tostring(workspace:GetAttribute("late")) .. " / source " .. #s.Source"""),
 'endless game': ('--@ server\nreturn 1\n--@ server max=5s\nwhile true do end\n', None), 'endless edit': ('--@ edit max=3s\nwhile true do end\n', None), 'after': ('--@ edit\nreturn "a new Studio works"\n', None),
}
if __name__ == '__main__':
    want = sys.argv[1:] or list(Q)
    with turn(gb=1.8, minutes=3, who='short'), Studio('ask', minutes=3) as S:
        for name in want:
            text, link = Q[name]; print(f'===== {name}'); n = len(S.log.lines)
            if link:      # the same through the link, while the game still runs
                real = S.close
                def close():
                    try:
                        S.linked('return 42', 'Server'); print('  LINK, server:', S.L.lua(S.id, link, 'Server').wait()[:900]); S.linked('return 42', 'Client'); print('  LINK, client:', S.L.lua(S.id, link, 'Client').wait()[:900])
                    except Broken as e: print('  LINK', e)
                    S.close = real; real()
                S.behind and S.behind.join(); S.ready or S.open(raw.HERE + 'saved.rbxl'); S.close = close
            a = S.run(raw.HERE + 'saved.rbxl', text)
            whole = {'long': "0123456789|é%" * 30000, 'megabyte': "0123456789|é%" * 72000}.get(name)
            if whole: print('  letters', [len(p['value'][0]) for p in a['parts']], 'right', [p['value'][0] == whole for p in a['parts']], a['line'][-4:])
            elif name == 'flood': print(' ', a['word'], a.get('why', ''), len(a['parts']), 'answers, all right:', [p['value'] for p in a['parts'][1:]] == [x for k in range(20) for x in ([k, 'z' * 5000], [k, 'w' * 5000])], '| noise', len(a['log']), a['line'][-1], '| noise lines cut:', sum(not re.fullmatch(r'flood Noise\d\d+ \d+y{200}', x) for _, x in a['log'] if x.startswith('flood')))
            elif name == 'rights': [print('  ', p['kind'], json.dumps(p['value'], ensure_ascii=False)) for p in a['parts']]
            else: tell(a)
            S.behind.join() if S.behind else None
            if S.why: print('  close refused', len(S.why), 'times:', S.why[0]); S.why = []
