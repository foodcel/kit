--@ job hidden check
--@ server
_G.y = workspace.Door.CFrame.Y
_G.top = _G.y
workspace.Door:GetPropertyChangedSignal("CFrame"):Connect(function() _G.low = math.min(_G.low or 1e9, workspace.Door.CFrame.Y) end)
return workspace.Laser.Enabled, workspace.Door.Open.Value
--@ click "Open vault"
--@ server until workspace.Door.Open.Value max=10s
_G.t = os.clock()
return workspace.Laser.Enabled
--@ server until not workspace.Door.Open.Value max=12s
local shut = os.clock() - _G.t
task.wait(1.5)
assert(math.abs(workspace.Door.CFrame.Y - _G.y) < 0.05, "the door is not back: " .. workspace.Door.CFrame.Y .. " was " .. _G.y)
assert(not workspace.Laser.Enabled, "the laser is still on")
assert(_G.low < _G.y - 10, "the door never went down")
assert(shut > 2 and shut < 6.5, "open for " .. shut)
return shut
--@ click "Open vault"
--@ server until workspace.Door.Open.Value max=10s
--@ server until not workspace.Door.Open.Value max=12s
task.wait(1.5)
assert(math.abs(workspace.Door.CFrame.Y - _G.y) < 0.05, "second time: the door is not back")
workspace.Laser.Enabled = true
--@ server until workspace.Door.Open.Value max=10s
--@ noerrors
