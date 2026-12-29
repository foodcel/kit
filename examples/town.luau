--@ job build Town
--@ edit
-- A small square at dusk, all of it made here. The laser opens the vault's door.
local Lighting = game:GetService("Lighting")
Lighting.ClockTime, Lighting.Brightness, Lighting.Ambient, Lighting.OutdoorAmbient = 17.75, 2, Color3.fromRGB(70, 66, 92), Color3.fromRGB(96, 88, 120)
Lighting.FogColor, Lighting.FogEnd = Color3.fromRGB(196, 140, 128), 900
for _, old in workspace:GetChildren() do
	if old:IsA("BasePart") and not old:IsA("Terrain") or old:IsA("SpawnLocation") then old:Destroy() end
end

local function part(name, size, at, color, material, class, parent)
	local p = Instance.new(class or "Part")
	p.Name, p.Size, p.CFrame, p.Color, p.Material = name, size, at, Color3.fromHex(color), material or Enum.Material.SmoothPlastic
	p.Anchored, p.TopSurface, p.BottomSurface = true, Enum.SurfaceType.Smooth, Enum.SurfaceType.Smooth
	p.Parent = parent or workspace
	return p
end
local V, C, M = Vector3.new, CFrame.new, Enum.Material
part("Ground", V(400, 2, 400), C(0, -1, 0), "5d7a4a", M.Grass)
part("Square", V(74, 0.4, 60), C(0, 0.2, 0), "8b8078", M.Cobblestone)
part("Road", V(16, 0.3, 400), C(0, 0.1, 60), "8b8078", M.Cobblestone)
local spawn = part("Spawn", V(8, 0.4, 8), C(0, 0.5, 40), "a89c90", M.Slate, "SpawnLocation")
spawn.Neutral = true

local function house(x, z, turn, wall, roof, floors)
	local model = Instance.new("Model")
	model.Name, model.Parent = "House", workspace
	local at, h = C(x, 0, z) * CFrame.Angles(0, math.rad(turn), 0), floors * 9
	part("Wall", V(18, h, 16), at * C(0, h / 2, 0), wall, M.Plaster, nil, model)
	for side = -1, 1, 2 do
		part("Roof", V(20, 8, 9), at * C(0, h + 4, side * 4.5) * CFrame.Angles(0, side > 0 and math.pi or 0, 0), roof, M.RoofShingles, "WedgePart", model)
	end
	part("Door", V(3.4, 6.4, 0.4), at * C(-4, 3.2, 8), "4a3324", M.WoodPlanks, nil, model)
	for floor = 0, floors - 1 do
		for i = floor == 0 and 1 or -1, 1 do
			local lit = (x + i * 7 + floor * 3) % 4 ~= 0
			part("Frame", V(3.8, 4.4, 0.3), at * C(i * 5, floor * 9 + 5.4, 8), "efe6d6", M.Wood, nil, model)
			part("Window", V(3, 3.6, 0.4), at * C(i * 5, floor * 9 + 5.4, 8.05), lit and "a8702c" or "39415c", lit and M.Neon or M.Glass, nil, model)
		end
	end
	part("Chimney", V(2.4, 6, 2.4), at * C(6, h + 6, -2), "7c4a3c", M.Brick, nil, model)
end
house(-44, -14, 90, "d8c2a0", "a5503c", 2)
house(-44, 12, 90, "c9d0c4", "7d4a3a", 1)
house(44, -14, -90, "d9b7a0", "8c4436", 2)
house(44, 12, -90, "bfc7d4", "a5503c", 2)
house(-24, -44, 0, "e2d3b4", "7d4a3a", 2)
house(24, -44, 0, "cbb8a4", "a5503c", 3)

for _, at in { V(-22, 0, -20), V(22, 0, -20), V(-22, 0, 20), V(22, 0, 20) } do
	part("Post", V(0.6, 11, 0.6), C(at + V(0, 5.5, 0)), "2c2f36", M.Metal)
	local bulb = part("Lamp", V(1.8, 1.8, 1.8), C(at + V(0, 11.6, 0)), "b88746", M.Neon)
	local light = Instance.new("PointLight")
	light.Color, light.Range, light.Brightness, light.Parent = Color3.fromHex("ffc46b"), 26, 0.9, bulb
end
for i = 1, 14 do
	local a = i / 14 * math.pi * 2
	local at = V(math.cos(a) * 92, 0, math.sin(a) * 84 - 10)
	if math.abs(at.X) > 14 then
		part("Trunk", V(2, 9, 2), C(at + V(0, 4.5, 0)), "5b4030", M.Wood)
		part("Leaves", V(11, 11, 11), C(at + V(0, 13, 0)) * CFrame.Angles(i, i * 2, 0), "4d6e3c", M.Grass)
	end
end

-- The vault at the end of the square
part("VaultLeft", V(7, 14, 8), C(-8.5, 7, -30), "565c68", M.Concrete)
part("VaultRight", V(7, 14, 8), C(8.5, 7, -30), "565c68", M.Concrete)
part("VaultTop", V(24, 3, 8), C(0, 15.5, -30), "474c57", M.Concrete)
part("Inside", V(10, 14, 0.4), C(0, 7, -33.8), "8a5f2a", M.Neon)
local door = part("Door", V(10, 14, 1.2), C(0, 7, -27), "9aa3b2", M.DiamondPlate)
local open = Instance.new("BoolValue")
open.Name, open.Parent = "Open", door
local function eye(x)
	local p = part("Eye", V(1, 1, 1), C(x, 5, -24), "2c2f36", M.Metal)
	local a = Instance.new("Attachment")
	a.Parent = p
	return a
end
local laser = Instance.new("Beam")
laser.Name, laser.Attachment0, laser.Attachment1, laser.Enabled = "Laser", eye(-7), eye(7), false
laser.Width0, laser.Width1, laser.FaceCamera, laser.LightEmission = 0.5, 0.5, true, 1
laser.Color, laser.Transparency, laser.Parent = ColorSequence.new(Color3.fromHex("ff3b30")), NumberSequence.new(0), workspace

local script = Instance.new("Script")
script.Name, script.Source, script.Parent = "Vault", [[
local laser, door = workspace.Laser, workspace.Door
laser:GetPropertyChangedSignal("Enabled"):Connect(function()
	if not laser.Enabled then return end
	local up = game:GetService("TweenService"):Create(door, TweenInfo.new(1), { CFrame = door.CFrame + Vector3.new(0, -13.6, 0) })
	up:Play()
	up.Completed:Wait()
	door.Open.Value = true
end)
]], game:GetService("ServerScriptService")
return #workspace:GetDescendants()
--@ save Town.rbxl
