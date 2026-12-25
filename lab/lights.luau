--@ job a lamp that stands still
--@ client
local RS = game:GetService("RunService")
local L = game:GetService("Lighting")
local f = Instance.new("Folder", workspace)
local function part(i) local p = Instance.new("Part") p.Anchored = true p.Size = Vector3.new(2, 2, 2) p.Position = Vector3.new(i * 3 - 10, 6, -10) p.Parent = f return p end
local function lamp(kind, shadows) local p = part(1) local l = Instance.new(kind, p) l.Shadows = shadows l.Range = 20 l.Brightness = 2 return l, p end
_G.n = 0
lamp("PointLight", false)
--@ shot a
--@ shot b
--@ client return _G.n
--@ job brightness flickers, no shadows
--@ client
local RS = game:GetService("RunService")
local L = game:GetService("Lighting")
local f = Instance.new("Folder", workspace)
local function part(i) local p = Instance.new("Part") p.Anchored = true p.Size = Vector3.new(2, 2, 2) p.Position = Vector3.new(i * 3 - 10, 6, -10) p.Parent = f return p end
local function lamp(kind, shadows) local p = part(1) local l = Instance.new(kind, p) l.Shadows = shadows l.Range = 20 l.Brightness = 2 return l, p end
_G.n = 0
local l = lamp("PointLight", false) RS.PreRender:Connect(function() _G.n += 1 l.Brightness = 1 + math.random() end)
--@ shot a
--@ shot b
--@ client return _G.n
--@ job brightness flickers, with shadows
--@ client
local RS = game:GetService("RunService")
local L = game:GetService("Lighting")
local f = Instance.new("Folder", workspace)
local function part(i) local p = Instance.new("Part") p.Anchored = true p.Size = Vector3.new(2, 2, 2) p.Position = Vector3.new(i * 3 - 10, 6, -10) p.Parent = f return p end
local function lamp(kind, shadows) local p = part(1) local l = Instance.new(kind, p) l.Shadows = shadows l.Range = 20 l.Brightness = 2 return l, p end
_G.n = 0
local l = lamp("PointLight", true) RS.PreRender:Connect(function() _G.n += 1 l.Brightness = 1 + math.random() end)
--@ shot a
--@ shot b
--@ client return _G.n
--@ job flickers ten times a second
--@ client
local RS = game:GetService("RunService")
local L = game:GetService("Lighting")
local f = Instance.new("Folder", workspace)
local function part(i) local p = Instance.new("Part") p.Anchored = true p.Size = Vector3.new(2, 2, 2) p.Position = Vector3.new(i * 3 - 10, 6, -10) p.Parent = f return p end
local function lamp(kind, shadows) local p = part(1) local l = Instance.new(kind, p) l.Shadows = shadows l.Range = 20 l.Brightness = 2 return l, p end
_G.n = 0
local l = lamp("PointLight", false) task.spawn(function() while true do _G.n += 1 l.Brightness = 1 + math.random() task.wait(0.1) end end)
--@ shot a
--@ shot b
--@ client return _G.n
--@ job flickers twice a second
--@ client
local RS = game:GetService("RunService")
local L = game:GetService("Lighting")
local f = Instance.new("Folder", workspace)
local function part(i) local p = Instance.new("Part") p.Anchored = true p.Size = Vector3.new(2, 2, 2) p.Position = Vector3.new(i * 3 - 10, 6, -10) p.Parent = f return p end
local function lamp(kind, shadows) local p = part(1) local l = Instance.new(kind, p) l.Shadows = shadows l.Range = 20 l.Brightness = 2 return l, p end
_G.n = 0
local l = lamp("PointLight", false) task.spawn(function() while true do _G.n += 1 l.Brightness = 1 + math.random() task.wait(0.5) end end)
--@ shot a
--@ shot b
--@ client return _G.n
--@ job a lamp on a thing that moves
--@ client
local RS = game:GetService("RunService")
local L = game:GetService("Lighting")
local f = Instance.new("Folder", workspace)
local function part(i) local p = Instance.new("Part") p.Anchored = true p.Size = Vector3.new(2, 2, 2) p.Position = Vector3.new(i * 3 - 10, 6, -10) p.Parent = f return p end
local function lamp(kind, shadows) local p = part(1) local l = Instance.new(kind, p) l.Shadows = shadows l.Range = 20 l.Brightness = 2 return l, p end
_G.n = 0
local l, p = lamp("PointLight", false) RS.PreRender:Connect(function() _G.n += 1 p.CFrame = CFrame.new(math.sin(os.clock()) * 5, 6, -10) end)
--@ shot a
--@ shot b
--@ client return _G.n
--@ job a lamp on the player who stands
--@ client
local RS = game:GetService("RunService")
local L = game:GetService("Lighting")
local f = Instance.new("Folder", workspace)
local function part(i) local p = Instance.new("Part") p.Anchored = true p.Size = Vector3.new(2, 2, 2) p.Position = Vector3.new(i * 3 - 10, 6, -10) p.Parent = f return p end
local function lamp(kind, shadows) local p = part(1) local l = Instance.new(kind, p) l.Shadows = shadows l.Range = 20 l.Brightness = 2 return l, p end
_G.n = 0
local c = game.Players.LocalPlayer.Character or game.Players.LocalPlayer.CharacterAdded:Wait() local h = c:WaitForChild("Head") local l = Instance.new("SpotLight", h) l.Range = 30
--@ shot a
--@ shot b
--@ client return _G.n
--@ job the time of day runs
--@ client
local RS = game:GetService("RunService")
local L = game:GetService("Lighting")
local f = Instance.new("Folder", workspace)
local function part(i) local p = Instance.new("Part") p.Anchored = true p.Size = Vector3.new(2, 2, 2) p.Position = Vector3.new(i * 3 - 10, 6, -10) p.Parent = f return p end
local function lamp(kind, shadows) local p = part(1) local l = Instance.new(kind, p) l.Shadows = shadows l.Range = 20 l.Brightness = 2 return l, p end
_G.n = 0
RS.PreRender:Connect(function() _G.n += 1 L.ClockTime = (os.clock() / 10) % 24 end)
--@ shot a
--@ shot b
--@ client return _G.n
--@ job ambient light changes
--@ client
local RS = game:GetService("RunService")
local L = game:GetService("Lighting")
local f = Instance.new("Folder", workspace)
local function part(i) local p = Instance.new("Part") p.Anchored = true p.Size = Vector3.new(2, 2, 2) p.Position = Vector3.new(i * 3 - 10, 6, -10) p.Parent = f return p end
local function lamp(kind, shadows) local p = part(1) local l = Instance.new(kind, p) l.Shadows = shadows l.Range = 20 l.Brightness = 2 return l, p end
_G.n = 0
RS.PreRender:Connect(function() _G.n += 1 L.Ambient = Color3.new(math.random() / 4, 0, 0) end)
--@ shot a
--@ shot b
--@ client return _G.n
--@ job exposure changes
--@ client
local RS = game:GetService("RunService")
local L = game:GetService("Lighting")
local f = Instance.new("Folder", workspace)
local function part(i) local p = Instance.new("Part") p.Anchored = true p.Size = Vector3.new(2, 2, 2) p.Position = Vector3.new(i * 3 - 10, 6, -10) p.Parent = f return p end
local function lamp(kind, shadows) local p = part(1) local l = Instance.new(kind, p) l.Shadows = shadows l.Range = 20 l.Brightness = 2 return l, p end
_G.n = 0
RS.PreRender:Connect(function() _G.n += 1 L.ExposureCompensation = math.random() / 4 end)
--@ shot a
--@ shot b
--@ client return _G.n
--@ job fog changes
--@ client
local RS = game:GetService("RunService")
local L = game:GetService("Lighting")
local f = Instance.new("Folder", workspace)
local function part(i) local p = Instance.new("Part") p.Anchored = true p.Size = Vector3.new(2, 2, 2) p.Position = Vector3.new(i * 3 - 10, 6, -10) p.Parent = f return p end
local function lamp(kind, shadows) local p = part(1) local l = Instance.new(kind, p) l.Shadows = shadows l.Range = 20 l.Brightness = 2 return l, p end
_G.n = 0
local a = Instance.new("Atmosphere", L) RS.PreRender:Connect(function() _G.n += 1 a.Density = 0.3 + math.random() / 10 end)
--@ shot a
--@ shot b
--@ client return _G.n
--@ job colour grading changes
--@ client
local RS = game:GetService("RunService")
local L = game:GetService("Lighting")
local f = Instance.new("Folder", workspace)
local function part(i) local p = Instance.new("Part") p.Anchored = true p.Size = Vector3.new(2, 2, 2) p.Position = Vector3.new(i * 3 - 10, 6, -10) p.Parent = f return p end
local function lamp(kind, shadows) local p = part(1) local l = Instance.new(kind, p) l.Shadows = shadows l.Range = 20 l.Brightness = 2 return l, p end
_G.n = 0
local a = Instance.new("ColorCorrectionEffect", L) RS.PreRender:Connect(function() _G.n += 1 a.Contrast = math.random() / 10 end)
--@ shot a
--@ shot b
--@ client return _G.n
--@ job a flickering lamp 900 studs away
--@ client
local RS = game:GetService("RunService")
local L = game:GetService("Lighting")
local f = Instance.new("Folder", workspace)
local function part(i) local p = Instance.new("Part") p.Anchored = true p.Size = Vector3.new(2, 2, 2) p.Position = Vector3.new(i * 3 - 10, 6, -10) p.Parent = f return p end
local function lamp(kind, shadows) local p = part(1) local l = Instance.new(kind, p) l.Shadows = shadows l.Range = 20 l.Brightness = 2 return l, p end
_G.n = 0
local l, p = lamp("PointLight", false) p.Position = Vector3.new(0, 6, 900) RS.PreRender:Connect(function() _G.n += 1 l.Brightness = 1 + math.random() end)
--@ shot a
--@ shot b
--@ client return _G.n
--@ job a flickering lamp that is off
--@ client
local RS = game:GetService("RunService")
local L = game:GetService("Lighting")
local f = Instance.new("Folder", workspace)
local function part(i) local p = Instance.new("Part") p.Anchored = true p.Size = Vector3.new(2, 2, 2) p.Position = Vector3.new(i * 3 - 10, 6, -10) p.Parent = f return p end
local function lamp(kind, shadows) local p = part(1) local l = Instance.new(kind, p) l.Shadows = shadows l.Range = 20 l.Brightness = 2 return l, p end
_G.n = 0
local l = lamp("PointLight", false) l.Enabled = false RS.PreRender:Connect(function() _G.n += 1 l.Brightness = 1 + math.random() end)
--@ shot a
--@ shot b
--@ client return _G.n
