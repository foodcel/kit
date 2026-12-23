-- Writes a place of about 19 MB as a build tool would: no Terrain, no Camera, few services, no surface that Studio could pack. usage: lune run bare.luau -- <out.rbxl>
local R, a = require("@lune/roblox"), require("@lune/process").args
local g, words, n = R.Instance.new("DataModel"), {"local", "function", "return", "speed", "door", "-- TODO", "x", "=", "12.5", "coin", "\n", "\n\t", "end", "é"}, 7
local function text(size) local t = {} for i = 1, size / 5 do n = (n * 16807) % 2147483647 t[i] = words[n % #words + 1] end return table.concat(t, " ") end
local function new(class, parent, name) local i = R.Instance.new(class) i.Name = name i.Parent = parent return i end
new("Folder", g:GetService("Workspace"), "Map") g:GetService("Lighting") g:GetService("StarterPlayer") g:GetService("SoundService")
for i = 1, 30 do
	local f = new("Folder", g:GetService("ReplicatedStorage"), "Pack" .. i) f:SetAttribute("Index", i) f:AddTag("Pack")
	for k = 1, 100 do new("ModuleScript", f, "Module" .. k).Source = text(16000) new("StringValue", f, "Data" .. k).Value = text(400) end
end
new("Script", g:GetService("ServerScriptService"), "Main").Source = "print('hi') -- TODO\n"
require("@lune/fs").writeFile(a[#a], R.serializePlace(g))
