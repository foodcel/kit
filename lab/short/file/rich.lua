-- Fills a small place with everything an agent may ask about, awkward cases included. Runs in Studio's Edit world; Studio saves the file.
local function new(class, parent, props) local i = Instance.new(class) for k, v in props or {} do i[k] = v end i.Parent = parent return i end
local T, map = game:GetService("CollectionService"), new("Folder", workspace, {Name = "Map"})
for i = 1, 300 do
	local p = new("Part", map, {Name = "Brick" .. i % 7, Anchored = i % 3 == 0, Size = Vector3.new(i % 5 + .1, .3, i / 7), Color = Color3.new(i / 300, .5, .123), Material = i % 2 == 0 and Enum.Material.Wood or Enum.Material.Neon, Transparency = i % 4 * .1, CanCollide = i % 6 ~= 0})
	p.CFrame = CFrame.new(i * 1.1, i / 3, -i) * CFrame.Angles(i, i / 2, 0) p:SetAttribute("Price", i * 1.1) if i % 10 == 0 then T:AddTag(p, "Coin") T:AddTag(p, "Alpha") end
end
local house = new("Model", workspace, {Name = "House"})
local wall = new("Part", house, {Name = "Wall", Size = Vector3.new(10, 8, 1), Position = Vector3.new(-20, 4.1, 0), BrickColor = BrickColor.new("Bright red"), Anchored = true})
local roof = new("WedgePart", house, {Name = "Roof", Size = Vector3.new(10, 3, 9), CFrame = CFrame.new(-20, 9.6, 0) * CFrame.Angles(0, .7, 0), CustomPhysicalProperties = PhysicalProperties.new(2, .3, .5)})
house.PrimaryPart = wall wall.PivotOffset = CFrame.new(0, -4, 0) new("WeldConstraint", wall, {Part0 = wall, Part1 = roof}) new("Attachment", wall, {Position = Vector3.new(0, 1, .5)}) new("PointLight", wall, {Brightness = 2.2, Range = 13})
new("Decal", wall, {Texture = "rbxassetid://1234", Face = Enum.NormalId.Back}) new("Model", workspace, {Name = "NoPrimary"}) new("Part", workspace.NoPrimary, {Name = "Only", Position = Vector3.new(3, 3, 3)})
new("MeshPart", house, {Name = "Mesh", Size = Vector3.new(2, 3, 4)}) new("SpecialMesh", wall, {MeshType = Enum.MeshType.Sphere, Scale = Vector3.new(1, 2, 3)})
pcall(function() local hole = Instance.new("Part") hole.Size = Vector3.new(3, 3, 3) hole.Position = wall.Position local u = wall:SubtractAsync({hole}) u.Name = "Union" u.Parent = house end)
workspace.Terrain:FillBlock(CFrame.new(0, -20, 0), Vector3.new(64, 16, 64), Enum.Material.Grass)
-- names that bite: doubled, dotted, like a member, like a child of a child, long, empty, not ASCII
local odd = new("Folder", workspace, {Name = "Odd"})
for _, n in {"Twin", "Twin", "a.b", "Clone", "Changed", "Name", "Size", "Value", "Touched", "", "Zoë 火", "GetChildren", "Parent2", "Archivable", "Raycast", "ClassName"} do new("Part", odd, {Name = n, Anchored = true}) end
new("Folder", odd.Twin, {Name = "Deep"}) new("Folder", odd.Twin.Deep, {Name = "Goal"}) new("Folder", odd, {Name = "Goal"}) new("Folder", workspace, {Name = "Raycast"})
local v = new("Folder", game.ReplicatedStorage, {Name = "Values"})
new("NumberValue", v, {Name = "Third", Value = 1 / 3}) new("NumberValue", v, {Name = "Inf", Value = math.huge}) new("NumberValue", v, {Name = "Nan", Value = 0 / 0}) new("IntValue", v, {Name = "Big", Value = 2 ^ 53}) new("IntValue", v, {Name = "Coins", Value = 250})
new("StringValue", v, {Name = "Text", Value = "line one\nline two\0end é"}) new("BoolValue", v, {Name = "Flag", Value = true}) new("ObjectValue", v, {Name = "Ref", Value = wall}) new("ObjectValue", v, {Name = "NoRef"})
new("Vector3Value", v, {Name = "Vec", Value = Vector3.new(.1, -0, 1e10)}) new("CFrameValue", v, {Name = "Frame", Value = CFrame.Angles(.1, .2, .3)}) new("Color3Value", v, {Name = "Col", Value = Color3.new(.1, .5, 2)}) new("BrickColorValue", v, {Name = "Brick", Value = BrickColor.new("Lime green")})
v:SetAttribute("S", "text") v:SetAttribute("N", .1) v:SetAttribute("B", false) v:SetAttribute("V", Vector3.new(1, 2.5, .1)) v:SetAttribute("C", Color3.new(.2, .4, .6)) v:SetAttribute("U", UDim2.new(.1, 2, .3, 4)) v:SetAttribute("F", CFrame.new(1, 2, 3)) v:SetAttribute("R", NumberRange.new(1, 2)) v:SetAttribute("Bc", BrickColor.new("Really red")) v:SetAttribute("Font", Font.new("rbxasset://fonts/families/Roboto.json"))
v:SetAttribute("Seq", NumberSequence.new(0, 1)) v:SetAttribute("Cs", ColorSequence.new(Color3.new(1, 0, 0), Color3.new(0, 0, 1))) v:SetAttribute("Rect", Rect.new(1, 2, 3, 4)) v:SetAttribute("E", Enum.Material.Wood)
local g = new("ScreenGui", game.StarterGui, {Name = "Shop", ResetOnSpawn = false}) local f = new("Frame", g, {Name = "Main", Size = UDim2.new(.5, 10, .3, 0), Position = UDim2.fromScale(.25, .1), AnchorPoint = Vector2.new(.5, 0), BackgroundColor3 = Color3.fromRGB(20, 30, 40)})
new("TextLabel", f, {Name = "Title", Text = "Shop <b>1</b>", RichText = true, TextSize = 24, Font = Enum.Font.GothamBold, TextColor3 = Color3.fromRGB(255, 200, 1)}) new("TextButton", f, {Name = "Buy", Text = "Buy", Visible = false}) new("ImageLabel", f, {Image = "rbxassetid://99"}) new("UIListLayout", f, {Padding = UDim.new(0, 4)}) new("UICorner", f)
new("Script", game.ServerScriptService, {Name = "Main", Source = "-- TODO: fix\nlocal M = require(game.ReplicatedStorage.Config)\nprint(M.speed)\n"}) new("Script", game.ServerScriptService, {Name = "Off", Disabled = true, Source = "print('off')\r\nwait(1)"}) new("LocalScript", game.StarterPlayer.StarterPlayerScripts, {Name = "Cam", Source = "local cam = workspace.CurrentCamera"})
new("ModuleScript", game.ReplicatedStorage, {Name = "Config", Source = "return {speed = 16, name = 'x'}"}) new("Script", game.ReplicatedStorage, {Name = "Client", RunContext = Enum.RunContext.Client, Source = "print(1)"})
new("Sound", game.SoundService, {Name = "Ding", SoundId = "rbxassetid://1", Volume = .3, Looped = true}) new("ParticleEmitter", wall, {Rate = 5, Size = NumberSequence.new(1, 0), Color = ColorSequence.new(Color3.new(1, 0, 0))}) new("RemoteEvent", game.ReplicatedStorage, {Name = "BuyItem"}) new("Folder", game.ServerStorage, {Name = "Gone", Archivable = false})
new("Atmosphere", game.Lighting, {Density = .4}) game.Lighting.ClockTime = 6.3 workspace.Gravity = 100 game.Players.RespawnTime = 3 new("Humanoid", house, {MaxHealth = 250}) new("Tool", game.StarterPack, {Name = "Sword"}) new("Team", game:GetService("Teams"), {Name = "Red", TeamColor = BrickColor.new("Bright red")})
return #workspace:GetDescendants(), house:FindFirstChild("Union") ~= nil
