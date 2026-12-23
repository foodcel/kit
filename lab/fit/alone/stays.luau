--@ job stays
--@ edit
local s = Instance.new("Script") s.Name = "Lost" s.RunContext = Enum.RunContext.Server s.Source = "print(1)" s.Parent = game.ReplicatedStorage
--@ game players=0
--@ server
return "must not run"
