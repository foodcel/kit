--@ job a camera that the game has set to Scriptable is the same after a picture (kit do blank lab/shot/camera.luau)
--@ client
local c = workspace.CurrentCamera
c.CameraType = Enum.CameraType.Scriptable
c.CFrame = CFrame.new(1, 30, 60)
--@ shot of=Workspace.Baseplate
--@ client
local c = workspace.CurrentCamera
assert(c.CameraType == Enum.CameraType.Scriptable and c.CFrame == CFrame.new(1, 30, 60), tostring(c.CameraType) .. " " .. tostring(c.CFrame))
--@ job a piece of a moving menu is the first picture, and Town.raw beside Town.png stays
--@ client
local g = Instance.new("ScreenGui")
g.Name = "Shop"
local f = Instance.new("Frame")
f.Name, f.Size, f.BackgroundColor3, f.BorderSizePixel = "Box", UDim2.fromOffset(200, 100), Color3.new(1, 1, 1), 0
f.Parent = g
g.Parent = game.Players.LocalPlayer.PlayerGui
local t = 0
game:GetService("RunService").RenderStepped:Connect(function(dt) t += dt f.Position = UDim2.fromOffset(100 + 250 * (math.floor(t) % 5), 300) end)
--@ shot of=PlayerGui.Shop.Box to=Town.png
--@ shot again of=PlayerGui.Shop.Box
--@ shot third of=PlayerGui.Shop.Box
--@ job aimed in plain Edit, and with the server alone
--@ edit
local p = Instance.new("Part")
p.Name, p.Size, p.Position, p.Color, p.Anchored = "Tall", Vector3.new(4, 20, 4), Vector3.new(60, 10, 0), Color3.new(1, 0, 0), true
p.Parent = workspace
--@ shot edit of=Workspace.Tall
--@ game players=0
--@ server return 1
--@ shot alone of=Workspace.Tall
