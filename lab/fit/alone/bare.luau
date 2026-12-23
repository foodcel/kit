--@ job bare
--@ edit
local m = Instance.new("ModuleScript") m.Name = "Net" m.Source = 'local ask = game:GetService("RunService").IsClient return ask(game:GetService("RunService"))' m.Parent = game.ReplicatedStorage
--@ game players=0
