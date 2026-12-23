--@ job shot
--@ edit
local p = Instance.new("Part") p.Name = "Tower" p.Anchored = true p.Size = Vector3.new(4, 20, 4) p.Position = Vector3.new(0, 10, 0) p.Color = Color3.new(1, 0, 0) p.Parent = workspace
--@ game players=0
--@ server
workspace.Tower.Color = Color3.new(0, 0, 1)
return "blue"
--@ shot of=Workspace.Tower
--@ server
return "after the picture"
