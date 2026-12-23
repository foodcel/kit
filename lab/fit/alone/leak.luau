--@ job leak alone
--@ edit
local m = Instance.new("ModuleScript") m.Name = "State" m.Source = "return { n = 0 }" m.Parent = game.ReplicatedStorage
require(m).n = 5
_G.leak, shared.leak = "from edit", "from edit"
local s = Instance.new("Script") s.Source = 'local m = require(game.ReplicatedStorage.State) workspace:SetAttribute("seen", m.n) m.n += 1' s.Parent = workspace
return require(m).n
--@ game players=0
--@ server
task.wait(0.5)
return workspace:GetAttribute("seen"), require(game.ReplicatedStorage.State).n, tostring(_G.leak), tostring(shared.leak), tostring(_G.KIT)
