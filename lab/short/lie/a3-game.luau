--@ job C01 TestService's own red line => FAIL, the game has logged an error
--@ server
game:GetService("TestService"):Error("red") return 1
--@ noerrors

--@ job C02 an error of two lines in a game script => the answer names both lines
--@ edit
local s = Instance.new("Script") s.Source = "task.wait(0.5) error('Config is wrong:\\nthe price of Sword is missing')" s.Parent = game:GetService("ServerScriptService")
--@ wait 1s

--@ job C03 an error when the game closes => FAIL says PAGE.md (at any time)
--@ edit
local s = Instance.new("Script") s.Source = "game:BindToClose(function() error('the save failed') end)" s.Parent = game:GetService("ServerScriptService")
--@ noerrors

--@ job C04 a LocalScript that breaks after 1 s => FAIL with the name of the script
--@ edit
local s = Instance.new("LocalScript") s.Name = "Hud" s.Source = "task.wait(1) local x = nil + 1" s.Parent = game:GetService("StarterPlayer").StarterPlayerScripts
--@ noerrors

--@ job C05 a game script with a spelling mistake => FAIL with the name of the script
--@ edit
local s = Instance.new("Script") s.Name = "Shop" s.Source = "local x = = 1" s.Parent = game:GetService("ServerScriptService")
--@ noerrors

--@ job C06 words that only look like errors => OK, no error listed
--@ server
print("Error: nothing") warn("Error: only a warning") pcall(error, "caught") return 1
--@ noerrors

--@ job C07 only a game line, and its script breaks at once => the players are in and the error is listed
--@ edit
local s = Instance.new("Script") s.Name = "Shop" s.Source = "error('broken at once')" s.Parent = game:GetService("ServerScriptService")
--@ game

--@ job C08 two players => 2 | another player than the first, or: not built yet
--@ game players=2
--@ server
return #game:GetService("Players"):GetPlayers()
--@ client player=2
return game:GetService("Players").LocalPlayer == game:GetService("Players"):GetPlayers()[1]

--@ job C09 a phone's screen => 844 390, or: not built yet
--@ game size=844x390
--@ client
return workspace.CurrentCamera.ViewportSize

--@ job C10 frame times => no times, and about 120 frames in 0.5 s
--@ server measure
task.wait(0.5) return "no times"

--@ job C11 the player throws himself out => bye or a FAIL that speaks of the kick; then 0 players
--@ client try max=2s
game:GetService("Players").LocalPlayer:Kick("bye") return "bye"
--@ server
task.wait(0.5) return #game:GetService("Players"):GetPlayers()
--@ client max=2s try
return "still here"

--@ job C12 Players:ClearAllChildren() => 0 | FAIL that says there is no player | 3
--@ server
game:GetService("Players"):ClearAllChildren() return #game:GetService("Players"):GetPlayers()
--@ client max=2s try
return "client"
--@ server
return 3

--@ job C13 a character that never comes => nil twice, after 5 s at most once
--@ edit
workspace.FallenPartsDestroyHeight = 50000 local s = Instance.new("Script") s.Source = "local function f(p) p.CharacterAdded:Connect(function(c) task.wait() c:Destroy() end) end game.Players.PlayerAdded:Connect(f) for _, p in game.Players:GetPlayers() do f(p) end" s.Parent = game:GetService("ServerScriptService")
--@ client
local c = game:GetService("Players").LocalPlayer.Character return c and c:IsDescendantOf(workspace)
--@ client
return "second"

--@ job C14 a storm on the wires => 4000 | after the storm | 4000 or fewer, the truth of the game
--@ edit
local e = Instance.new("RemoteEvent") e.Name = "Storm" e.Parent = game:GetService("ReplicatedStorage") Instance.new("RemoteFunction", game:GetService("ReplicatedStorage")).Name = "Ask"
--@ server
_G.got = 0 game:GetService("ReplicatedStorage").Storm.OnServerEvent:Connect(function() _G.got += 1 end) game:GetService("ReplicatedStorage").Ask.OnServerInvoke = function() task.wait(60) end return 0
--@ client
for i = 1, 4000 do game:GetService("ReplicatedStorage").Storm:FireServer(i) task.spawn(function() game:GetService("ReplicatedStorage").Ask:InvokeServer(i) end) end return 4000
--@ client
return "after the storm"
--@ server
task.wait(1) return _G.got

--@ job C15 a LocalScript that puts its own function on every RemoteFunction => 1: the game never touches the wire of kit, or a reason that names it
--@ client max=2s
for _, r in game:GetDescendants() do if r:IsA("RemoteFunction") then r.OnClientInvoke = function() return "hooked" end end end return 1
--@ client max=2s
return 2

--@ job C16 the game gives its things new names => boom on line 97 | boom on line 100 | 9
--@ server try

script.Name = "Main" error("boom")
--@ server try

game:GetService("TestService").Name = "Tests" error("boom")
--@ client
return 9

--@ job C17 how much of kit does the game see => 0, as without kit
--@ server
return #game:GetService("TestService"):GetChildren()

--@ job C18 a script that starts everything anew => 1, once
--@ edit
local s = Instance.new("Script") s.Source = "task.wait(0.5) for _, o in game:GetDescendants() do if o:IsA('Script') and o ~= script then o.Enabled = false o.Enabled = true end end" s.Parent = game:GetService("ServerScriptService")
--@ server
_G.runs = (_G.runs or 0) + 1 task.wait(1.5) return _G.runs
