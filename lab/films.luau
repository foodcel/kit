--@ job the agent films, and takes a picture meanwhile
--@ client
local p = Instance.new("Part") p.Anchored = true p.Position = Vector3.new(0, 6, -10) p.Parent = workspace
local l = Instance.new("PointLight", p) game:GetService("RunService").PreRender:Connect(function() l.Brightness = 1 + math.random() end)
--@ shot before
--@ studio video_capture {"datamodel_type": "Client", "is_start": true}
--@ client task.wait(1)
--@ shot while try
--@ studio video_capture {"datamodel_type": "Client", "is_start": false}
--@ shot after
--@ shot after2
--@ client task.wait(6)
--@ shot after3
--@ job a client that never waits
--@ client
local p = Instance.new("Part") p.Anchored = true p.Position = Vector3.new(0, 6, -10) p.Parent = workspace
local l = Instance.new("PointLight", p) game:GetService("RunService").PreRender:Connect(function() l.Brightness = 1 + math.random() end)
task.spawn(function() task.wait(1.2) local t = os.clock() while os.clock() - t < 6 do end end)
--@ shot one
--@ shot two
--@ client task.spawn(function() task.wait(.2) local t = os.clock() while os.clock() - t < 6 do end end) task.wait(.1)
--@ shot three
--@ shot four
--@ job a name on the screen, cut out
--@ client
local p = Instance.new("Part") p.Anchored = true p.Position = Vector3.new(0, 6, -10) p.Parent = workspace
local l = Instance.new("PointLight", p) game:GetService("RunService").PreRender:Connect(function() l.Brightness = 1 + math.random() end)
local g = Instance.new("ScreenGui", game.Players.LocalPlayer.PlayerGui) g.Name = "Shop" local b = Instance.new("TextLabel", g) b.Name = "Title" b.Size = UDim2.fromOffset(400, 60) b.Position = UDim2.new(1, -420, 1, -80) b.Text = "Corner words 123" b.TextSize = 30
--@ shot all
--@ shot title of=PlayerGui.Shop.Title
--@ job the agent asks Studio itself, right after a film
--@ client
local p = Instance.new("Part") p.Anchored = true p.Position = Vector3.new(0, 6, -10) p.Parent = workspace
local l = Instance.new("PointLight", p) game:GetService("RunService").PreRender:Connect(function() l.Brightness = 1 + math.random() end)
--@ shot one
--@ studio screen_capture {"datamodel_type": "Client", "capture_id": "mine"}
--@ shot two
--@ job is Roblox's own menu in a film
--@ client
local p = Instance.new("Part") p.Anchored = true p.Position = Vector3.new(0, 6, -10) p.Parent = workspace
local l = Instance.new("PointLight", p) _G.hook = game:GetService("RunService").PreRender:Connect(function() l.Brightness = 1 + math.random() end)
--@ shot film1
--@ client task.wait(8)
--@ shot film2
--@ client _G.hook:Disconnect() task.wait(6)
--@ shot normal
