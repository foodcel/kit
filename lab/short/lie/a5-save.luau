--@ job S01 what a saved file holds => 5 | nothing saved, because the server part fails
--@ edit
workspace:SetAttribute("S01", 1) return 5
--@ save C:/tmp/kit-new/lie/s01.rbxl
--@ server
error("no")

--@ job S02 a broken part with try before the save => saved, S02 is 1
--@ edit try
workspace:SetAttribute("S02", 1) error("half")
--@ edit
return workspace:GetAttribute("S02")
--@ save C:/tmp/kit-new/lie/s02.rbxl

--@ job S03 every kind of change: attribute, terrain, a script's text, a thing that says it is not to be kept, the web switch => saved with all but the Archivable one, which must be told
--@ edit
workspace:SetAttribute("S03", "é 1") workspace.Terrain:FillBlock(CFrame.new(0, 50, 0), Vector3.new(16, 16, 16), Enum.Material.Rock)
local s = Instance.new("Script") s.Name = "S03" s.Source = "print('é')\n-- end" s.Parent = game:GetService("ServerScriptService")
local p = Instance.new("Part") p.Name = "Unkept" p.Archivable = false p.Parent = workspace
game:GetService("HttpService").HttpEnabled = true
return workspace.Terrain:CountCells()
--@ server
return game:GetService("HttpService").HttpEnabled, workspace:FindFirstChild("Unkept") ~= nil, workspace.Terrain:CountCells()
--@ save C:/tmp/kit-new/lie/s03.rbxl
