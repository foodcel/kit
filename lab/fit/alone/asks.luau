--@ job asks
--@ edit
local m = Instance.new("ModuleScript") m.Name = "Net" m.Source = 'return { client = game:GetService("RunService"):IsClient() }' m.Parent = game.ReplicatedStorage
--@ game players=0
--@ server
return "must not run"
