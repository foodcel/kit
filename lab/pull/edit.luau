-- plays the owner's hand: changes a built place the way somebody in Studio would. usage: lune run edit in.rbxl out.rbxl
local fs, process, roblox = require("@lune/fs"), require("@lune/process"), require("@lune/roblox")
local I = roblox.Instance
local g = roblox.deserializePlace(fs.readFile(process.args[1]))
local done = {}
local function say(s) table.insert(done, s) end
local rs, ws, li = g:GetService("ReplicatedStorage"), g:GetService("Workspace"), g:GetService("Lighting")
-- 1 a script's text, 2 a deleted script, 3 a new script beside others
local mods = {}
for _, d in rs:GetDescendants() do if d.ClassName == "ModuleScript" then table.insert(mods, d) end end
if mods[1] then mods[1].Source = mods[1].Source .. "\n-- changed by hand\n"; say("text of " .. mods[1]:GetFullName()) end
for i = #mods, 1, -1 do local m = mods[i]; if m.Parent.Parent ~= rs and m.Parent ~= rs and #m:GetChildren() == 0 then say("deleted " .. m:GetFullName()); m:Destroy(); break end end
if mods[2] then local n = I.new("ModuleScript"); n.Name = "NewByHand"; n.Source = "return 42\n"; n.Parent = mods[2].Parent; say("new " .. n:GetFullName()) end
-- 4 a part of the map moved and coloured
for _, d in ws:GetDescendants() do
	if d:IsA("BasePart") and d.ClassName ~= "Terrain" then d.Transparency = 0.5; d.CFrame = d.CFrame * roblox.CFrame.new(0, 3, 0); say("moved " .. d:GetFullName()); break end
end
-- 5 a new model in Workspace, 6 a service's property, 7 an attribute on a service, 8 a service the project does not name, 9 a tag and attribute on a new thing
local f = I.new("Model"); f.Name = "HandMade"; local p = I.new("Part"); p.Name = "Step"; p.Size = roblox.Vector3.new(4, 1, 4); p.Anchored = true; p:SetAttribute("Speed", 7); p:AddTag("Hot"); p.Parent = f; f.Parent = ws; say("new Workspace.HandMade")
li.ClockTime = 3.25; say("Lighting.ClockTime")
ws:SetAttribute("HandNote", "hi"); say("Workspace attribute HandNote")
local t = I.new("Team"); t.Name = "Reds"; t.Parent = g:GetService("Teams"); say("new Teams.Reds")
local te = ws:FindFirstChildOfClass("Terrain"); if te then te.WaterWaveSize = 0.4; say("Terrain.WaterWaveSize") else say("(no Terrain in the built place)") end
fs.writeFile(process.args[2], roblox.serializePlace(g))
for _, s in done do print("edit: " .. s) end
