-- somebody else's program: adds a folder to a place file, or lists what lies in it. his.luau add <file> <name> <out>   |   his.luau list <file>...
local fs, process, roblox, serde = require("@lune/fs"), require("@lune/process"), require("@lune/roblox"), require("@lune/serde")
local args = process.args
if args[1] == "add" then
	local game = roblox.deserializePlace(fs.readFile(args[2]))
	local folder = roblox.Instance.new("Folder")
	folder.Name = args[3]
	folder.Parent = game:GetService("Workspace")
	fs.writeFile(args[4], roblox.serializePlace(game))
	return
end
local all = {}
for n = 2, #args do
	local workspace, found = roblox.deserializePlace(fs.readFile(args[n])):GetService("Workspace"), {}
	for _, child in workspace:GetChildren() do
		if child.Name:match("^[mH]_") then table.insert(found, child.Name) end
	end
	for name in workspace:GetAttributes() do
		if name:match("^a_") then table.insert(found, name) end
	end
	all[args[n]] = found
end
print(serde.encode("json", all))
