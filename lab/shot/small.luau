--@ job every kind of wish on the small place
--@ edit
-- A small place of our own to take pictures of: a house with a room and a door, a sign, a car, a tower far away, two signs of one name, a shop menu.
local function part(name, size, at, color, parent, more)
	local p = Instance.new("Part")
	p.Name, p.Size, p.CFrame, p.Color, p.Anchored = name, size, typeof(at) == "CFrame" and at or CFrame.new(at), color, true
	p.TopSurface = Enum.SurfaceType.Smooth
	for k, v in more or {} do (p :: any)[k] = v end
	p.Parent = parent or workspace
	return p
end
local function group(name, parent)
	local m = Instance.new("Model")
	m.Name = name
	m.Parent = parent or workspace
	return m
end
local function board(p, words, face)
	local g = Instance.new("SurfaceGui")
	g.Face, g.SizingMode, g.PixelsPerStud = face, Enum.SurfaceGuiSizingMode.PixelsPerStud, 40
	local t = Instance.new("TextLabel")
	t.Size, t.Text, t.TextScaled, t.BackgroundColor3, t.TextColor3 = UDim2.fromScale(1, 1), words, true, Color3.new(1, 1, 1), Color3.new(0, 0, 0)
	t.Parent = g
	g.Parent = p
end
local rgb, V = Color3.fromRGB, Vector3.new
for _, x in workspace:GetChildren() do if not x:IsA("Terrain") and not x:IsA("Camera") then x:Destroy() end end
part("Ground", V(400, 2, 400), V(0, -1, 0), rgb(90, 140, 80))
part("Spawn", V(8, 1, 8), V(0, .5, 60), rgb(200, 200, 200))
local house = group("House")
local wall = rgb(190, 150, 110)
part("Back", V(40, 16, 1), V(0, 8, -20), wall, house)
part("Left", V(1, 16, 40), V(-20, 8, 0), wall, house)
part("Right", V(1, 16, 40), V(20, 8, 0), wall, house)
part("FrontA", V(16, 16, 1), V(-12, 8, 20), wall, house)
part("FrontB", V(16, 16, 1), V(12, 8, 20), wall, house)
part("Over", V(8, 6, 1), V(0, 13, 20), wall, house)
part("Roof", V(42, 1, 42), V(0, 16.5, 0), rgb(130, 50, 40), house)
part("Front Door", V(8, 10, .6), V(0, 5, 20), rgb(60, 90, 200), house)
part("Lamp", V(2, 1, 2), V(0, 15, 0), rgb(255, 240, 200), house, { Material = Enum.Material.Neon })
local chest = group("Chest", house)
part("Box", V(5, 3, 3), V(-12, 1.5, -15), rgb(140, 90, 30), chest)
part("Lid", V(5.2, .6, 3.2), V(-12, 3.3, -15), rgb(230, 190, 40), chest)
board(part("Sign", V(14, 7, .4), CFrame.new(50, 8, 10) * CFrame.Angles(0, math.rad(200), 0), rgb(80, 80, 80)), "OPEN TILL NINE", Enum.NormalId.Front)
part("Fence", V(24, 4, 1), CFrame.new(47, 2, -2) * CFrame.Angles(0, math.rad(20), 0), rgb(120, 80, 40))
for i = 1, 2 do board(part("Post", V(5, 5, .3), V(-50, 3, 20 - 30 * i), rgb(80, 80, 80)), "POST " .. i, Enum.NormalId.Back) end
local car = group("Car v2.5")
part("Body", V(12, 3, 6), V(45, 3, 60), rgb(210, 40, 40), car)
part("Cabin", V(6, 2.5, 5), V(44, 5.7, 60), rgb(40, 40, 50), car)
for i, x in { -4, 4 } do for j, z in { -3, 3 } do part("Wheel", V(1, 3, 3), CFrame.new(45 + x, 1.5, 60 + z) * CFrame.Angles(0, math.rad(90), 0), rgb(20, 20, 20), car, { Shape = Enum.PartType.Cylinder }) end end
part("Tower", V(10, 90, 10), V(-150, 45, -150), rgb(120, 120, 200))
local wire = Instance.new("Folder")
wire.Name = "Empty"
wire.Parent = workspace
local yard = Instance.new("Folder")
yard.Name = "Yard"
yard.Parent = workspace
for i = 1, 3 do part("Bench", V(10, 2, 3), V(-60, 1, 60 + 12 * i), rgb(230, 190, 40), yard) end
local s = Instance.new("Script")
s.Name = "Rules"
s.Parent = workspace
local gui = Instance.new("ScreenGui")
gui.Name, gui.ResetOnSpawn = "Shop", false
local f = Instance.new("Frame")
f.Name, f.Size, f.Position, f.BackgroundColor3 = "Window", UDim2.fromOffset(420, 300), UDim2.new(1, -460, .5, -150), rgb(30, 34, 46)
f.Parent = gui
for i, words in { "SHOP", "Red sword   120 coins", "Blue shield   80 coins", "Fine print in twelve points" } do
	local t = Instance.new(i == 2 and "TextButton" or "TextLabel")
	t.Name, t.Text, t.TextSize, t.Size, t.Position = i == 2 and "Buy" or "Line" .. i, words, ({ 34, 22, 22, 12 })[i], UDim2.new(1, -40, 0, 50), UDim2.fromOffset(20, i * 65 - 55)
	t.BackgroundColor3, t.TextColor3 = rgb(50, 60, 80), rgb(255, 255, 255)
	t.Parent = f
end
local hidden = f:Clone()
hidden.Name, hidden.Visible = "Settings", false
hidden.Parent = gui
gui.Parent = game:GetService("StarterGui")
return #workspace:GetDescendants()
--@ shot whole
--@ shot house of=Workspace.House
--@ shot door of="Workspace.House.Front Door"
--@ shot sign of=Workspace.Sign
--@ shot posts of=Workspace.Post[1],Workspace.Post[2]
--@ shot car of="Workspace.Car v2.5"
--@ shot dots of=Workspace.House["Front Door"]
--@ shot wheel of="Workspace.Car v2.5.Wheel[3]"
--@ shot typo of=Workspace.Hause.Chest try
--@ shot nosize of=Workspace.Empty try
--@ shot benches of=Workspace.Yard
--@ shot early of=Character try
--@ client return 1
--@ shot gfirst
--@ shot gme of=Character
--@ shot ghead of=Players.LocalPlayer.Character.Head
--@ shot gchest of=Workspace.House.Chest
--@ shot gwindow of=PlayerGui.Shop.Window
--@ shot gmenu of=PlayerGui.Shop
--@ shot gbuy of=PlayerGui.Shop.Window.Buy
--@ shot ghidden of=PlayerGui.Shop.Settings try
--@ client game:GetService("RunService").RenderStepped:Connect(function() workspace.CurrentCamera.CFrame=CFrame.new(0,80,0)*CFrame.Angles(-1.2,os.clock(),0) end)
--@ shot gown of=Workspace.Sign
--@ client
local c = workspace.CurrentCamera
local a = c.CFrame
task.wait(.1)
assert(a.LookVector:Dot(c.CFrame.LookVector) < 1, "the game's own camera stands still after the picture")
assert(game.Players.LocalPlayer.PlayerGui.Shop.Enabled, "the menu is not back")
