--@ job each frame takes 60 ms
--@ client
_G.busy = 0.06
game:GetService("RunService").PreRender:Connect(function() local t = os.clock() while os.clock() - t < _G.busy do end end)
--@ shot a
--@ shot b
--@ job each frame takes 120 ms
--@ client
_G.busy = 0.12
game:GetService("RunService").PreRender:Connect(function() local t = os.clock() while os.clock() - t < _G.busy do end end)
--@ shot a
--@ shot b
--@ job each frame takes 180 ms
--@ client
_G.busy = 0.18
game:GetService("RunService").PreRender:Connect(function() local t = os.clock() while os.clock() - t < _G.busy do end end)
--@ shot a
--@ shot b
--@ job each frame takes 240 ms
--@ client
_G.busy = 0.24
game:GetService("RunService").PreRender:Connect(function() local t = os.clock() while os.clock() - t < _G.busy do end end)
--@ shot a
--@ shot b
--@ job each frame takes 300 ms
--@ client
_G.busy = 0.3
game:GetService("RunService").PreRender:Connect(function() local t = os.clock() while os.clock() - t < _G.busy do end end)
--@ shot a
--@ shot b
--@ job each frame takes 400 ms
--@ client
_G.busy = 0.4
game:GetService("RunService").PreRender:Connect(function() local t = os.clock() while os.clock() - t < _G.busy do end end)
--@ shot a
--@ shot b
--@ job a lamp flickers for 2.9 s: Studio's own picture comes while the film is made
--@ wait 4s
--@ client
local lamp = Instance.new("PointLight", Instance.new("Part", workspace)) lamp.Parent.Anchored = true lamp.Parent.Position = Vector3.new(0, 6, -10)
local t = os.clock() local c c = game:GetService("RunService").PreRender:Connect(function() if os.clock() - t > 2.9 then c:Disconnect() end lamp.Brightness = 1 + math.random() end)
--@ shot a
--@ shot b
