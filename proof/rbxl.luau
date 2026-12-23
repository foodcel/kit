-- Real .rbxl helper for proof/kill.py, proof/row.py, and proof/liar.py (0 SurfaceAppearance, 0 MaterialVariant).
-- Usage:
--   lune run proof/rbxl.luau make <out.rbxl> <secret> <counter>
--   lune run proof/rbxl.luau apply <src.rbxl> <out.rbxl> <tag_or_dash> <inc_counter_0_or_1>
--   lune run proof/rbxl.luau check <path.rbxl>
local fs = require("@lune/fs")
local roblox = require("@lune/roblox")
local serde = require("@lune/serde")
local args = require("@lune/process").args

local cmd = args[1]

if cmd == "make" then
	local out, secret, counter = args[2], args[3], tonumber(args[4]) or 0
	local g = roblox.Instance.new("DataModel")
	local ws = roblox.Instance.new("Workspace")
	ws.Name = "Workspace"
	ws:SetAttribute("KitSecret", secret)
	ws:SetAttribute("KitCounter", counter)
	ws.Parent = g
	local p = roblox.Instance.new("Part")
	p.Name = "Base"
	p.Anchored = true
	p.Size = roblox.Vector3.new(16, 1, 16)
	p.Parent = ws
	fs.writeFile(out, roblox.serializePlace(g))
	print("OK")
elseif cmd == "apply" then
	local src, out, tag, inc = args[2], args[3], args[4], tonumber(args[5]) or 0
	local g = roblox.deserializePlace(fs.readFile(src))
	local ws = g:GetService("Workspace")
	if tag and tag ~= "-" then
		local f = roblox.Instance.new("Folder")
		f.Name = "KitEdit_" .. tag
		f.Parent = ws
	end
	if inc ~= 0 then
		local n = tonumber(ws:GetAttribute("KitCounter")) or 0
		ws:SetAttribute("KitCounter", n + inc)
		local f = roblox.Instance.new("Folder")
		f.Name = "KitOnce_" .. tostring(n + inc)
		f.Parent = ws
	end
	fs.writeFile(out, roblox.serializePlace(g))
	print(serde.encode("json", {
		secret = tostring(ws:GetAttribute("KitSecret") or ""),
		counter = tonumber(ws:GetAttribute("KitCounter")) or 0,
	}))
elseif cmd == "check" then
	local path = args[2]
	local ok, g = pcall(function()
		return roblox.deserializePlace(fs.readFile(path))
	end)
	if not ok then
		print(serde.encode("json", { ok = false, err = tostring(g) }))
		return
	end
	local ws = g:GetService("Workspace")
	local tags = {}
	for _, ch in ws:GetChildren() do
		if ch.ClassName == "Folder" and string.sub(ch.Name, 1, 8) == "KitEdit_" then
			tags[#tags + 1] = string.sub(ch.Name, 9)
		end
	end
	table.sort(tags)
	print(serde.encode("json", {
		ok = true,
		secret = tostring(ws:GetAttribute("KitSecret") or ""),
		counter = tonumber(ws:GetAttribute("KitCounter")) or 0,
		tags = tags,
	}))
else
	error("unknown cmd: " .. tostring(cmd))
end
