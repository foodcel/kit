-- the same empty place under the three light styles a file can ask for
local fs, roblox, process = require("@lune/fs"), require("@lune/roblox"), require("@lune/process")
for name, set in { Soft = { "Soft", false }, Realistic = { "Realistic", false }, RealisticBest = { "Realistic", true } } do
	local g = roblox.deserializePlace(fs.readFile(process.args[1]))
	local l = g:GetService("Lighting")
	l.Technology = roblox.Enum.Technology.Unified
	l.LightingStyle = roblox.Enum.LightingStyle[set[1]]
	l.PrioritizeLightingQuality = set[2]
	l.GlobalShadows = true
	l.Brightness = 2
	fs.writeFile(process.args[2] .. "/shade-" .. name .. ".rbxl", roblox.serializePlace(g))
end
