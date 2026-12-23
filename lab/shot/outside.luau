--@ job a camera that the game has set to Scriptable is the same after a picture (kit do blank lab/shot/outside.luau)
--@ client
local c = workspace.CurrentCamera
c.CameraType = Enum.CameraType.Scriptable
c.CFrame = CFrame.new(1, 30, 60)
--@ shot of=Workspace.Baseplate
--@ client
local c = workspace.CurrentCamera
assert(c.CameraType == Enum.CameraType.Scriptable and c.CFrame == CFrame.new(1, 30, 60), tostring(c.CameraType) .. " " .. tostring(c.CFrame))
