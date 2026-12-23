-- lune run maps.luau make <out> : a place with 60 surfaces and 12 material variants, some with a known pack, some with attributes
-- lune run maps.luau list <place>... : for each place, one line for each map of each surface: where it is, which property, what it says
local fs, roblox = require("@lune/fs"), require("@lune/roblox")
local MAPS = { "ColorMap", "MetalnessMap", "NormalMap", "RoughnessMap", "EmissiveMaskContent", "ColorMapContent", "MetalnessMapContent", "NormalMapContent", "RoughnessMapContent", "TexturePack" }
local args = require("@lune/process").args
if args[1] == "make" then
	local game = roblox.Instance.new("DataModel")
	local world = game:GetService("Workspace")
	for i = 1, 72 do
		local s = roblox.Instance.new(if i <= 60 then "SurfaceAppearance" else "MaterialVariant")
		s.Name = `s{i}`
		for k = 1, 4 do
			if (i + k) % 5 ~= 0 then
				s[MAPS[k]] = `rbxassetid://{7000000 + i * 10 + k}`
			end
		end
		if i % 3 == 0 then
			s:SetAttribute("mine", i)
		end
		if i <= 60 then
			local part = roblox.Instance.new("MeshPart")
			part.Name = `p{i}`
			s.Parent, part.Parent = part, world
		else
			s.Parent = game:GetService("MaterialService")
		end
	end
	fs.writeFile(args[2], roblox.serializePlace(game))
else
	for k = 2, #args do
		local game, n, all = roblox.deserializePlace(fs.readFile(args[k])), 0, {}
		for _, i in game:GetDescendants() do
			if i.ClassName == "SurfaceAppearance" or i.ClassName == "MaterialVariant" then
				n += 1
				for _, map in MAPS do
					local ok, value = pcall(function() return tostring((i :: any)[map]) end)
					if ok and value ~= "" and value ~= "nil" and not value:find("None") then
						table.insert(all, `{i:GetFullName()} {map} {value}`)
					end
				end
				for name, value in i:GetAttributes() do
					table.insert(all, `{i:GetFullName()} @{name} {value}`)
				end
			end
		end
		table.sort(all)
		print(`{n} surfaces, {#all} values`)
		fs.writeFile(`{args[k]}.maps`, table.concat(all, "\n"))
	end
end
