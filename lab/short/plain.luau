-- Makes a big place of our own: plain parts and scripts, no SurfaceAppearance, no MaterialVariant, so Studio has no texture packs to upload.
-- usage: lune run plain.luau <out.rbxl>      (no `--` between them)
local roblox, fs, process = require("@lune/roblox"), require("@lune/fs"), require("@lune/process")
local I, V, C = roblox.Instance, roblox.Vector3, roblox.CFrame
local game = I.new("DataModel")
local ws, rs, sss = game:GetService("Workspace"), game:GetService("ReplicatedStorage"), game:GetService("ServerScriptService")
math.randomseed(7) local function r(n) return math.random(0, n - 1) end
local floor = I.new("Part") floor.Name = "Baseplate" floor.Anchored = true floor.Size = V.new(2048, 16, 2048) floor.Position = V.new(0, -8, 0) floor.Parent = ws
local spawnAt = I.new("SpawnLocation") spawnAt.Anchored = true spawnAt.Position = V.new(0, 1, 0) spawnAt.Parent = ws
for m = 1, 300 do
	local model = I.new("Model") model.Name = "House" .. m
	for p = 1, 22 do
		local part = I.new("Part") part.Name = "Wall" .. p part.Anchored = true part.Size = V.new(1 + r(20), 1 + r(20), 1 + r(20))
		part.CFrame = C.new(r(1900) - 950, 5 + r(60), r(1900) - 950) * C.Angles(0, r(628) / 100, 0) part.Color = roblox.Color3.fromRGB(r(256), r(256), r(256)) part.Parent = model
	end
	model.Parent = ws
end
local letters = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789+/"
for m = 1, 600 do      -- modules full of text that does not shrink, so the file gets as big as a real map
	local out = table.create(700)
	for l = 1, 700 do local t = table.create(56) for k = 1, 56 do local c = 1 + r(64) t[k] = string.sub(letters, c, c) end out[l] = "-- " .. table.concat(t) end
	local s = I.new("ModuleScript") s.Name = "Data" .. m s.Source = table.concat(out, "\n") .. "\nreturn {}" s.Parent = m % 2 == 0 and rs or sss
end
local main = I.new("Script") main.Name = "Main" main.Source = 'print("the plain map runs", #workspace:GetDescendants())' main.Parent = sss
fs.writeFile(process.args[1], roblox.serializePlace(game)) print(#game:GetDescendants(), "instances")
