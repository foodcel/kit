--@ job right
--@ edit
local s = Instance.new("Script") s.Name = "NewStyle" s.RunContext = Enum.RunContext.Server s.Source = 'workspace:SetAttribute("newstyle", true) game.Players.PlayerAdded:Connect(function() workspace:SetAttribute("joined", true) end)' s.Parent = workspace
local p = Instance.new("Part") p.Name = "Drop" p.Size = Vector3.new(2, 2, 2) p.Position = Vector3.new(500, 30, 0) p.Parent = workspace
local f = Instance.new("Part") f.Anchored = true f.Size = Vector3.new(50, 1, 50) f.Position = Vector3.new(500, -0.5, 0) f.Parent = workspace
--@ game players=0
--@ server
task.wait(3)
return workspace:GetAttribute("newstyle"), workspace:GetAttribute("joined"), #game.Players:GetPlayers(), math.round(workspace.Drop.Position.Y)
--@ server
return "second part", game:GetService("RunService"):IsServer()
