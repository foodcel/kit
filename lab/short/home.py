# Where may our two scripts live, so that the agent's game does not trip over them? Which services run a Script with a RunContext, on which side, when; does it live on without a parent?
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from job import *
PUT = r'''for _, n in {"ReplicatedStorage", "ServerStorage", "ServerScriptService", "TestService", "JointsService", "LocalizationService", "MaterialService", "SoundService", "Lighting", "InsertService", "CollectionService", "StarterPlayer", "StarterPack", "ReplicatedFirst", "Chat", "TextChatService", "Teams", "VRService", "ProximityPromptService", "PolicyService"} do
	for _, ctx in {"Server", "Client"} do
		local ok, e = pcall(function() local s = Instance.new("Script") s.Name = "Q" .. ctx s.RunContext = Enum.RunContext[ctx]
		s.Source = [[local n, t0 = script.Parent.Name, os.clock() print("WHERE|" .. n .. "|]] .. ctx .. [[|clock " .. math.floor(time() * 1000) .. "|server " .. tostring(game:GetService("RunService"):IsServer()))
		if n == "SoundService" then script.Parent = nil task.wait(.5) print("WHERE|SoundService|]] .. ctx .. [[|lives on without a parent") end
		if n == "TestService" or n == "LocalizationService" or n == "MaterialService" then local c = script.Parent if "]] .. ctx .. [[" == "Server" then local r = Instance.new("RemoteFunction") r.Name = "ask" r.Parent = c task.spawn(function() local me = game.Players:GetPlayers()[1] or game.Players.PlayerAdded:Wait() print("WHERE|" .. n .. "|remote|says " .. tostring(r:InvokeClient(me))) end)
		else c:WaitForChild("ask").OnClientInvoke = function() return "hello" end end end]]
		s.Parent = game:GetService(n) end) if not ok then print("WHERE|" .. n .. "|" .. ctx .. "|refused " .. tostring(e)) end
	end
end return 42'''
with turn(gb=1.8, minutes=2, who='short'), Studio('home', minutes=2) as S:
    S.open(raw.HERE + 'saved.rbxl'); a = len(S.log.lines); print(S.L.lua(S.id, PUT).wait()); c = S.L.fly('start_stop_play', studio_id=S.id, is_start=True); t = now(); why = {}
    while c.t1 is None:      # what does a close say meanwhile? an id that does not exist can harm nothing, so ask only for the answer's words later
        time.sleep(.05)
    S.linked('return 42', 'Client'); time.sleep(1.5)
    for _, k, x in S.log.lines[a:]:
        if 'WHERE' in x or 'Error' in k: print(k[7:], x[:200])
    S.close(); print('close refused:', len(S.why), S.why[:1])
    # a close in the middle of the start of a game: at once, after 1 s, 2 s, 3 s
    for d in (0, 1, 2, 3):
        S.why = []; S.open(raw.HERE + 'saved.rbxl'); c = S.L.fly('start_stop_play', studio_id=S.id, is_start=True); time.sleep(d); t = now(); S.close(); print(f'close {d} s after the start: closed after {now() - t:.2f} s, refused {len(S.why)}: {S.why[:1]}', c.t1 and c.text[:150], flush=True)
