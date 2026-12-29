--@ job laser opens the door
--@ edit
Instance.new("Part", workspace).Name = "Mine"
--@ server
workspace.Laser.Enabled = true
--@ server until workspace.Door.Open.Value max=60s
--@ server return workspace:FindFirstChild("Mine") ~= nil
--@ shot
