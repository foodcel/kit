--@ job B01 a part over its max that never waits => FAIL, not over after 1 s
--@ server max=1s
local t = os.clock() while os.clock() - t < 2.5 do end return "late"

--@ job B02 until in all colours => 3 | zero | text | not true within 1 s, with the reason that Dor is no member | not true within 1 s | after the wait
--@ server until (function() _G.n = (_G.n or 0) + 1 return _G.n >= 3 end)()
return _G.n
--@ server until 0
return "zero"
--@ client until "false"
return "text"
--@ server until workspace.Dor.Open.Value max=1s try
return "ran"
--@ server until coroutine.yield() max=1s try
return "ran"
--@ client until task.wait(0.2) and _G.never == nil max=3s
return "after the wait"

--@ job B03 a part that ends its own thread => three times not over (or ended by itself) after 1 s, then woken | 5
--@ server max=1s try
coroutine.yield() return "ran"
--@ server max=1s try
task.cancel(coroutine.running()) return "ran"
--@ client max=1s try
coroutine.close(coroutine.running()) return "ran"
--@ server
local me = coroutine.running() task.delay(0.2, function() task.spawn(me, "woken") end) return (coroutine.yield())
--@ server
return 5

--@ job B04 what a part over its time leaves running => part 2 says 2 only; the old one does not write into R
--@ server max=1s try
task.wait(1.5) print("the old one") return "old"
--@ server
task.wait(1.5) return 2, R[1]

--@ job B05 recursion without an end, two functions => FAIL, stack overflow, one readable reason
--@ server try
local a, b function a(n) return b(n) + 1 end function b(n) return a(n) + 1 end return a(1)
--@ server
return "after"

--@ job B06 the game needs 17 s of work before its first frame (two scripts of 8.5 s) => OK, 1: Studio is well, the game is slow
--@ edit
for i = 1, 2 do local s = Instance.new("Script") s.Name = "Slow" .. i s.Source = "local t = os.clock() while os.clock() - t < 8.5 do end" s.Parent = game:GetService("ServerScriptService") end
--@ server
return 1

--@ job B07 a game that throws every player out => the server part needs no player: 7; the client part: FAIL, there is no player
--@ edit
local s = Instance.new("Script") s.Source = "local P = game:GetService('Players') local function out(p) p:Kick('private') end P.PlayerAdded:Connect(out) for _, p in P:GetPlayers() do out(p) end" s.Parent = game:GetService("ServerScriptService")
--@ server
return 7
--@ client max=2s
return "client"
