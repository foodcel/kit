-- (a) a small change, a check
--@ edit
local p = Instance.new("Part") p.Name = "Mine" p.Size = Vector3.new(4, 5, 6) p.Parent = workspace
return workspace.Mine.Size, #workspace:GetChildren()
