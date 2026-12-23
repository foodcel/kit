--# count descendants by class
local c = {} for _, d in workspace:GetDescendants() do c[d.ClassName] = (c[d.ClassName] or 0) + 1 end return c
--# count scripts in the usual places
local n = 0 for _, s in {game.ReplicatedStorage, game.ServerScriptService, game.StarterPlayer} do for _, d in s:GetDescendants() do if d:IsA("LuaSourceContainer") then n += 1 end end end return n
--# count everything in the game
return #game:GetDescendants()
--# list the services
local t = {} for _, s in game:GetChildren() do table.insert(t, s.Name) end return t
--# find by name, deep
local w = workspace:FindFirstChild("Wall", true) return w and w:GetFullName()
--# find by name: which of two
local g = workspace.Odd:FindFirstChild("Goal", true) return g:GetFullName()
--# order of children
local t = {} for i, c in workspace:GetChildren() do t[i] = c.Name end return t
--# order of descendants
local t = {} for i, c in game.ReplicatedStorage:GetDescendants() do t[i] = c.Name end return #t, table.concat(t, ","):sub(1, 3000)
--# path of an odd name
local t = {} for _, c in workspace.Odd:GetChildren() do table.insert(t, c:GetFullName()) end return t
--# path by dots
return workspace.House.Wall.Size.X, game.Workspace.House.Roof.Name
--# child that is not there
return workspace.House.Garage.Name
--# FindFirstChild that is not there
return workspace:FindFirstChild("Nope"), workspace.House:FindFirstChild("Garage") == nil
--# largest parts
local t = {} for _, p in workspace.Map:GetChildren() do if p:IsA("BasePart") then table.insert(t, {name = p.Name, v = p.Size.X * p.Size.Y * p.Size.Z}) end end
table.sort(t, function(a, b) return a.v > b.v end) return {t[1], t[2], t[3]}
--# sort with equal keys
local t = {} for i, p in workspace.Map:GetChildren() do table.insert(t, {i = i, n = p.Name}) end
table.sort(t, function(a, b) return a.n < b.n end) local o = {} for i, x in t do o[i] = x.i end return table.concat(o, " ")
--# positions of parts
local t = {} for i, p in workspace.Map:GetChildren() do t[i] = p.Position end return t[1], t[7], t[300]
--# nearest part to a point
local best, d = nil, math.huge for i, p in workspace.Map:GetChildren() do local m = (p.Position - Vector3.new(50, 10, -40)).Magnitude if m < d then best, d = i, m end end return best, d
--# sum of sizes
local s = Vector3.zero for _, p in workspace.Map:GetChildren() do s += p.Size end return s, s.X
--# unanchored parts
local n = 0 for _, p in workspace:GetDescendants() do if p:IsA("BasePart") and not p.Anchored then n += 1 end end return n
--# parts by material
local c = {} for _, p in workspace.Map:GetDescendants() do if p:IsA("BasePart") then c[p.Material.Name] = (c[p.Material.Name] or 0) + 1 end end return c
--# parts by material, item as key
local c = {} for _, p in workspace.Map:GetChildren() do c[p.Material] = (c[p.Material] or 0) + 1 end return c[Enum.Material.Wood], c[Enum.Material.Neon]
--# neon parts
local n = 0 for _, p in workspace.Map:GetChildren() do if p.Material == Enum.Material.Neon then n += 1 end end return n
--# colour as numbers
local c = workspace.Map:GetChildren()[5].Color return c.R, c.G, c.B
--# colour printed
return tostring(workspace.Map:GetChildren()[5].Color), workspace.Map:GetChildren()[5].Color:ToHex()
--# colour compared
return workspace.House.Wall.Color == Color3.fromRGB(196, 40, 28), workspace.House.Wall.BrickColor.Name
--# see-through parts
local n, s = 0, 0 for _, p in workspace.Map:GetChildren() do if p.Transparency > .1 then n += 1 s += p.Transparency end end return n, s
--# print a vector
print(workspace.House.Wall.Size, workspace.Map:GetChildren()[3].Size) return tostring(workspace.Map:GetChildren()[3].Size)
--# vector in a text
local p = workspace.Map:GetChildren()[4] return `{p.Name} at {p.Position} size {p.Size}`
--# print a CFrame
return tostring(workspace.Map:GetChildren()[4].CFrame)
--# CFrame components
return {workspace.Map:GetChildren()[4].CFrame:GetComponents()}
--# orientation
return workspace.House.Roof.Orientation, workspace.House.Roof.Rotation
--# CFrame product
return (workspace.House.Roof.CFrame * CFrame.new(1, 2, 3)).Position, workspace.House.Roof.CFrame.LookVector
--# mass
return workspace.House.Wall.Mass, workspace.House.Roof:GetMass()
--# bounding box
local cf, s = workspace.House:GetBoundingBox() return cf, s
--# extents
return workspace.House:GetExtentsSize()
--# pivots
return workspace.House:GetPivot(), workspace.NoPrimary:GetPivot(), workspace.House.Wall:GetPivot()
--# world pivot
return workspace.NoPrimary.WorldPivot, workspace.House.WorldPivot
--# primary part
return workspace.House.PrimaryPart, workspace.NoPrimary.PrimaryPart
--# weld ends
local w = workspace.House:FindFirstChildWhichIsA("WeldConstraint", true) return w.Part0, w.Part1, w.Enabled
--# attachment in the world
return workspace.House.Wall.Attachment.WorldPosition, workspace.House.Wall.Attachment.Position
--# abstract classes
local p, r = workspace.House.Wall, {} for _, c in {"BasePart", "PVInstance", "Instance", "Part", "FormFactorPart", "Object", "Model", "TriangleMeshPart", "part"} do r[c] = p:IsA(c) end return r
--# first child that is a
return workspace.House:FindFirstChildWhichIsA("BasePart"), workspace.House:FindFirstChildOfClass("BasePart"), workspace.House:FindFirstChildOfClass("WedgePart")
--# ancestors
local a = workspace.House.Wall.Attachment return a:FindFirstAncestorOfClass("Model"), a:FindFirstAncestorWhichIsA("PVInstance"), a:FindFirstAncestor("House"), a:IsDescendantOf(workspace), workspace.House:IsAncestorOf(a)
--# one attribute
return game.ReplicatedStorage.Values:GetAttribute("N"), game.ReplicatedStorage.Values:GetAttribute("S"), game.ReplicatedStorage.Values:GetAttribute("V"), game.ReplicatedStorage.Values:GetAttribute("Nope")
--# all attributes
return game.ReplicatedStorage.Values:GetAttributes()
--# sum an attribute
local s = 0 for _, p in workspace.Map:GetChildren() do s += p:GetAttribute("Price") or 0 end return s
--# tags of a part
return workspace.Map:GetChildren()[10]:GetTags(), workspace.Map:GetChildren()[10]:HasTag("Coin"), workspace.Map:GetChildren()[11]:HasTag("Coin")
--# tagged
local t = {} for _, p in game:GetService("CollectionService"):GetTagged("Coin") do table.insert(t, p.Name) end return t
--# search the sources
local r = {} for _, s in game.ServerScriptService:GetDescendants() do if s:IsA("LuaSourceContainer") then for n, l in s.Source:split("\n") do if l:find("TODO") then table.insert(r, s:GetFullName() .. ":" .. n) end end end end return r
--# length of all sources
local n, h = 0, 0 for _, r in {game.ReplicatedStorage, game.ServerScriptService, game.StarterPlayer} do for _, s in r:GetDescendants() do if s:IsA("LuaSourceContainer") then n += #s.Source for i = 1, #s.Source, 97 do h = (h * 31 + s.Source:byte(i)) % 2 ^ 32 end end end end return n, h
--# scripts that are off
local t = {} for _, s in game.ServerScriptService:GetDescendants() do if s:IsA("BaseScript") then t[s.Name] = {s.Enabled, s.Disabled, s.RunContext} end end return t
--# line ends
return (game.ServerScriptService.Off.Source:gsub("\r", "R"):gsub("\n", "N"))
--# string values
local n, h = 0, 0 for _, v in game.ReplicatedStorage:GetDescendants() do if v:IsA("StringValue") then n += 1 h = (h * 31 + #v.Value + (v.Value:byte(-1) or 0)) % 2 ^ 32 end end return n, h
--# all value objects
local t = {} for _, v in game.ReplicatedStorage.Values:GetChildren() do t[v.Name] = v.Value end return t
--# the module's table
return require(game.ReplicatedStorage.Config).speed
--# defaults not in the file
local p = workspace.House.Wall return p.CanQuery, p.CanTouch, p.CastShadow, p.Massless, p.Locked, p.CollisionGroup, p.Reflectance, p.Shape, p.TopSurface
--# physics numbers
return workspace.House.Roof.CustomPhysicalProperties, workspace.House.Wall.CustomPhysicalProperties, workspace.House.Roof.CurrentPhysicalProperties
--# velocity
return workspace.House.Wall.AssemblyLinearVelocity, workspace.House.Wall.Velocity
--# gui places
local f = game.StarterGui.Shop.Main return f.Position, f.Size, f.Size.X.Scale, f.AnchorPoint
--# gui on screen
return game.StarterGui.Shop.Main.AbsoluteSize, game.StarterGui.Shop.Main.AbsolutePosition
--# text label
local l = game.StarterGui.Shop.Main.Title return l.Text, l.ContentText, l.TextSize, l.Font, l.FontFace.Family, l.TextBounds
--# gui defaults
local f = game.StarterGui.Shop.Main return f.ZIndex, f.LayoutOrder, f.ClipsDescendants, f.BorderSizePixel, f.BorderColor3, f.Active, game.StarterGui.Shop.DisplayOrder, game.StarterGui.Shop.IgnoreGuiInset
--# settings of the world
return workspace.Gravity, workspace.StreamingEnabled, workspace.FallenPartsDestroyHeight, workspace.SignalBehavior
--# light
return game.Lighting.ClockTime, game.Lighting.TimeOfDay, game.Lighting.Technology, game.Lighting.Ambient, game.Lighting.Brightness
--# starter player
return game.StarterPlayer.CharacterWalkSpeed, game.StarterPlayer.CameraMaxZoomDistance, #game.StarterPlayer:GetChildren()
--# service not in the file
return game:GetService("MarketplaceService").Name, #game:GetService("ServerStorage"):GetChildren(), game:FindService("Teams") ~= nil
--# camera
return workspace.CurrentCamera.FieldOfView, workspace.CurrentCamera.ViewportSize
--# terrain
return workspace.Terrain.MaxExtents, workspace.Terrain:CountCells(), workspace.Terrain.WaterTransparency
--# raycast
local r = workspace:Raycast(Vector3.new(-20, 50, 0), Vector3.new(0, -100, 0)) return r and r.Instance, r and r.Position
--# parts in a box
return #workspace:GetPartBoundsInBox(CFrame.new(-20, 4, 0), Vector3.new(20, 20, 20))
--# mesh and union
local m, u = workspace.House.Mesh, workspace.House:FindFirstChild("Union") return m.MeshId, m.MeshSize, m.TextureID, u and u.Size, u and u.UsePartColor, u and u.TriangleCount
--# sound
return game.SoundService.Ding.SoundId, game.SoundService.Ding.Volume, game.SoundService.Ding.TimeLength, game.SoundService.Ding.PlaybackSpeed
--# seen before: parts as keys
local seen, n = {}, 0 for _ = 1, 2 do for _, p in workspace.Map:GetChildren() do if not seen[p] then seen[p] = true n += 1 end end end return n
--# parent chain
local t, i = {}, workspace.House.Wall.Attachment while i do table.insert(t, i.ClassName) i = i.Parent end return t
--# keys in their own order
local c, t = {}, {} for _, d in game.ReplicatedStorage:GetDescendants() do c[d.Name] = d.ClassName end for k in c do table.insert(t, k) end return table.concat(t, " "):sub(1, 2000)
--# new part, its defaults
local p = Instance.new("Part") return p.Size, p.Color, p.Material, p.Anchored, p.TopSurface, p.Name, p.Parent
--# new label, its defaults
local p = Instance.new("TextLabel") return p.Size, p.Text, p.TextSize, p.Font, p.BackgroundColor3, p.TextColor3
--# add a part
local p = Instance.new("Part") p.Name = "Added" p.Size = Vector3.new(4, 1, 4) p.Position = Vector3.new(0, 5, 0) p.Anchored = true p.Parent = workspace.NoPrimary return p.CFrame, #workspace.NoPrimary:GetChildren()
--# clone
local c = workspace.House:Clone() c.Name = "House2" c.Parent = game.ServerStorage return #c:GetDescendants(), c.PrimaryPart == c.Wall, c.PrimaryPart == workspace.House.Wall
--# clone what cannot be
return game.ServerStorage.Gone:Clone(), game.ServerStorage.Gone.Archivable
--# destroy
local x = Instance.new("Folder", game.ServerStorage) x.Name = "Tmp" x:Destroy() return x.Parent, game.ServerStorage:FindFirstChild("Tmp")
--# anchor all
local n = 0 for _, p in workspace.NoPrimary:GetDescendants() do if p:IsA("BasePart") and not p.Anchored then p.Anchored = true n += 1 end end return n, workspace.NoPrimary.Only.Anchored
--# set a colour, read it
local p = workspace.NoPrimary.Only p.Color = Color3.new(.1, .2, .3) return p.Color.R, p.Color == Color3.new(.1, .2, .3), p.BrickColor.Name
--# set a number, read it
local p = workspace.NoPrimary.Only p.Transparency = .1 return p.Transparency, p.Transparency == .1
--# set a size too small
local p = workspace.NoPrimary.Only p.Size = Vector3.new(0, -3, 5000) return p.Size
--# set a whole number to a fraction
local v = game.ReplicatedStorage.Values.Coins v.Value = 2.7 return v.Value
--# set an attribute and a tag
local p = workspace.NoPrimary.Only p:SetAttribute("Level", 3) p:SetAttribute("Name2", "a") p:AddTag("Shop") return p:GetAttribute("Level"), p:HasTag("Shop"), #p:GetTags()
--# set a source
local s = game.ServerScriptService.Main s.Source = s.Source:gsub("TODO", "DONE") return s.Source
--# set the wrong type
workspace.NoPrimary.Only.Anchored = "yes" return workspace.NoPrimary.Only.Anchored
--# set a number for a name
workspace.NoPrimary.Only.Name = 5 return workspace.NoPrimary:GetChildren()[1].Name
--# set an enum by its name
workspace.House.Roof.Material = "Slate" return workspace.House.Roof.Material
--# misspelled property
workspace.House.Roof.Colour = Color3.new() return 1
--# set what cannot be set
workspace.House.Roof.ClassName = "Part" return 1
--# misspelled read, caught
return pcall(function() return workspace.House.Roof.Colour end)
--# error text caught
local ok, e = pcall(function() return workspace.House.Garage.Name end) return ok, e
--# error with a line

local x = nil
return x.y
--# wait
local t = os.clock() task.wait(.05) return os.clock() - t >= .05
--# is it running
local R = game:GetService("RunService") return R:IsStudio(), R:IsEdit(), R:IsRunning(), game.PlaceId, game.Name
--# json
return game:GetService("HttpService"):JSONEncode({1, 2, {a = .1}}), game:GetService("HttpService"):JSONDecode("[1,2]")
--# type names
return typeof(workspace), type(workspace), typeof(Vector3.new()), type(Vector3.new()), typeof(Enum.Material.Wood), typeof(CFrame.new()), type(Color3.new())
--# numbers
return 1 / 3, math.floor(-2.5), math.round(2.5), 2 ^ 53 + 1, string.format("%.3f", 2.0005), math.sin(1e5), math.exp(1.1), 5 % -3
--# random with a seed
math.randomseed(7) return Random.new(42):NextInteger(1, 1000), math.random(1000)
