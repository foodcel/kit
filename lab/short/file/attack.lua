--# a child named like an event, by dot
return typeof(workspace.Odd.Touched), typeof(workspace.Odd.Changed)
--# a child named like a method, by dot
return typeof(workspace.Raycast), typeof(workspace.Odd.GetChildren), typeof(workspace.Odd.Clone)
--# old lower-case names of members
local m = workspace.NoPrimary m.Only.Name = "children" return typeof(m.children)
--# child named like a hidden old method
local t = {} for i, n in {"clone", "remove", "isA", "findFirstChild", "getChildren", "className", "archivable", "Remove"} do workspace.NoPrimary:GetChildren()[1].Name = n t[i] = typeof(workspace.NoPrimary[n]) end return t
--# terrain among the parts
local n, s = 0, 0 for _, p in workspace:GetDescendants() do if p:IsA("BasePart") then n += 1 s += p.Size.X end end return n, s
--# terrain is an anchored part
return workspace.Terrain.Anchored, workspace.Terrain:IsA("BasePart"), workspace.Terrain.Name
--# numbers next to the edge of 32 bits
local p = workspace.NoPrimary.Only p.Transparency = 1e-46 local a = p.Transparency p.Transparency = .30000001 return a, p.Transparency
--# transparency not a number
local p = workspace.NoPrimary.Only p.Transparency = 0 / 0 return p.Transparency
--# a name too long
local p = workspace.NoPrimary.Only p.Name = ("x"):rep(300) return #p.Name
--# a name with a zero byte
local p = workspace.NoPrimary.Only p.Name = "a\0b" return #p.Name, p.Name
--# a name that is not UTF-8
local p = workspace.NoPrimary.Only p.Name = "a\255b" return #p.Name, p.Name
--# rename decides who is found
local o = workspace.Odd o:GetChildren()[1].Name = "Zzz" o:GetChildren()[4].Name = "Twin" return o.Twin:GetFullName(), #o.Twin:GetChildren(), o:FindFirstChild("Deep", true)
--# rename a service
workspace.Name = "Space" return workspace.Name, workspace.House:GetFullName()
--# vector as a key
local t = {} for _, p in workspace.Map:GetChildren() do t[p.Size] = (t[p.Size] or 0) + 1 end local n = 0 for _ in t do n += 1 end return n, t[workspace.Map:GetChildren()[1].Size]
--# colour as a key
local t, n = {}, 0 for _ = 1, 2 do t[workspace.House.Wall.Color] = true end for _ in t do n += 1 end return n
--# colour maths by hand
local a, b = Color3.new(.1, .2, .3), Color3.fromRGB(300, -5, 2.7) return a.R, a.G == .2, b.R, b.G, b.B, a == Color3.new(.1, .2, .3)
--# vectors with odd numbers
return Vector3.new(1e39, 0 / 0, -0), Vector3.new(1, 2), Vector3.new() == Vector3.new(0, -0, 0), Vector3.new(16777217, .1, 1 / 3) * 3, Vector3.new(7, 8, 9) // 2, -Vector3.new(1, 2, 3)
--# order of attributes
local t = {} for k in game.ReplicatedStorage.Values:GetAttributes() do table.insert(t, k) end return table.concat(t, " ")
--# order of keys, many
local t, o = {}, {} for i, p in workspace.Map:GetChildren() do t[p.Name .. i] = i end for k in t do table.insert(o, k) end return table.concat(o, " ")
--# first key with next
return next({zebra = 1, apple = 2, Wall = 3, Roof = 4, House = 5}), next({[1.5] = 1, [2.5] = 2, [true] = 3})
--# sort that ties
local t, o = {}, {} for i, p in workspace.Map:GetChildren() do t[i] = {p.Transparency, i} end table.sort(t, function(a, b) return a[1] < b[1] end) for i, x in t do o[i] = x[2] end return table.concat(o, " ")
--# mathematics of the machine
local h = 0 for i = 1, 3000 do h = (h * 31 + math.floor(math.abs(math.sin(i) * math.exp(i / 100) + math.log(i) ^ 1.7 + math.atan2(i, 3) + math.cos(i * 1e5) + math.tan(i) + math.pow(i, .3)) * 1e9)) % 2 ^ 32 end return h, math.noise(1.5, 2.5, 3.5)
--# numbers as text
return tostring(1e15), tostring(1e21), tostring(.1 + .2), tostring(-0), string.format("%g %5.1f %d %x", 1e10, 2.25, 3, 255), tostring(2 ^ 63), 1e308 * 10 .. "", tostring(1 / 3)
--# parts in a text
return `{workspace.House.Wall} {workspace.House.Wall.Size} {workspace.House.Wall.Material}`, tostring(workspace.Odd:GetChildren()[3])
--# format with an object
return string.format("%s", workspace.House.Wall)
--# colour in a text
return `{workspace.House.Wall.Color}`
--# type names of everything
local p = workspace.House.Wall return typeof(p.Size), type(p.Size), typeof(p.CFrame), type(p.CFrame), typeof(p.Material), typeof(Enum), typeof(Enum.Material), type(Enum), typeof(p.GetChildren), typeof(nil), typeof(game)
--# find by a number
return workspace:FindFirstChild(5), workspace[1]
--# find with a third word
return workspace:FindFirstChild("Goal", 1)
--# dot call without the object
return workspace.GetChildren()
--# method of one object on another
return #workspace.GetChildren(workspace.House), workspace.IsA(workspace.House, "Model")
--# a class that does not exist
return workspace.House:IsA("Modell"), workspace.House:FindFirstChildOfClass("Modell")
--# class tree, all abstract names
local t = {} for _, c in {"LuaSourceContainer", "BaseScript", "GuiObject", "GuiBase2d", "LayerCollector", "GuiButton", "ValueBase", "WorldRoot", "ServiceProvider", "Object", "TriangleMeshPart", "FormFactorPart", "GuiLabel", "UIBase", "Light", "Pages"} do for _, r in {workspace, game.StarterGui, game.ServerScriptService, game.ReplicatedStorage} do for _, d in {r, unpack(r:GetDescendants())} do if d:IsA(c) then t[c .. d.ClassName] = true end end end end return t
--# deep search, order of the levels
local a = game.ReplicatedStorage.Values:GetChildren() a[1].Name = "Same" a[3].Name = "Same" return game.ReplicatedStorage:FindFirstChild("Same", true).ClassName, workspace.Odd:FindFirstChildWhichIsA("Folder", true):GetFullName()
--# whole numbers that are none
local v = game.ReplicatedStorage.Values return v.Big.Value, v.Big.Value + 1, v.Inf.Value, v.Nan.Value ~= v.Nan.Value, v.Text.Value
--# source set to Windows line ends
local s = game.ServerScriptService.Off s.Source = "a\r\nb" return #s.Source
--# source with a zero
local s = game.ServerScriptService.Off s.Source = "a\0b" return #s.Source
--# text on a label, read back plain
local l = game.StarterGui.Shop.Main.Title l.Text = "é <b>x</b>" return l.Text, l.ContentText
--# attribute with a name nobody may use
return workspace:GetAttribute("a b"), workspace:GetAttribute("")
--# an object nobody owns
return game.ReplicatedStorage.Values.NoRef.Value, game.ReplicatedStorage.Values.Ref.Value == workspace.House.Wall, game.Parent
--# script off through its other name
local s = game.ServerScriptService.Off return s.Disabled
--# game as a parent
return workspace.Parent == game, workspace:IsDescendantOf(game), workspace.House:FindFirstAncestorOfClass("DataModel"), workspace.House:FindFirstAncestorWhichIsA("ServiceProvider") == game, workspace.House:FindFirstAncestor("Ugc")
--# service by its name, not its class
return game:FindFirstChild("Workspace") == workspace, game.Workspace == workspace
--# a global nobody made
return foo == nil, script, _VERSION
--# a table of the system changed
string.trim = function() return "x" end return string.trim("  a ")
--# tables with holes
local t = {1, 2, nil, 4} t[6] = 6 return #t, select("#", unpack({1, nil, 3})), table.concat({1, 2.5, "a"}, "-"), #{n = 1, 1, 2, nil}
--# patterns
return ("a.b-c"):gsub("%p", "%%"), ("key = val"):match("(%w+)%s*=%s*(%w+)"), ("x"):rep(3, ","), ("%d"):format(3.0), ("abc"):find("b", 1, true), ("äö"):upper(), utf8.len("é"), ("a,b,,c"):split(",")
--# write to a list of children
local c = workspace:GetChildren() c[1] = nil table.insert(c, 1, 5) return #c, #workspace:GetChildren()
--# compare unlike things
return workspace.House.Wall == "Wall", workspace.House.Wall.Material == "Wood", workspace.House.Wall.Material == 512, Enum.Material.Wood.Value, Enum.Material.Wood == Enum.Material.Wood
--# invented item of an Enum
return Enum.Material.Wodo
--# hidden default of a missing value
local s = workspace.SpawnLocation return s.Locked, s.Shape, s.Reflectance, s.Material, s.Color, s.CollisionGroup, s.Size, s.CFrame.Position
--# child named like a callback, by dot
workspace.NoPrimary:GetChildren()[1].Name = "OnInvoke" return typeof(workspace.NoPrimary.OnInvoke)
