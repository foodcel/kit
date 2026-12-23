-- The fingerprint of a whole place, the same code in both worlds: per class and property one number over all its instances in tree order.
-- props(class) = the names to read. Result: {["Class.Property"] = number}, and ["#order"] over all names and depths.
local skip = {UniqueId = 1, HistoryId = 1, Parent = 1}      -- new in every session
return function(props, show, detail)
	local out, log, order = {}, {}, 7
	local function add(h, s) for i = 1, #s, 4096 do for _, b in {s:byte(i, i + 4095)} do h = (h * 31 + b) % 4294967296 end end return h end
	for _, name in {"Workspace", "Lighting", "ReplicatedFirst", "ReplicatedStorage", "ServerScriptService", "ServerStorage", "StarterGui", "StarterPack", "StarterPlayer", "SoundService", "Teams"} do
		local root = game:FindService(name)
		for i, d in root and {root, table.unpack(root:GetDescendants())} or {} do
			local c = d.ClassName order = add(order, c .. d.Name .. "<" .. d.Parent.Name)
			for _, p in props(c) do
				if not skip[p] then
					local ok, v = pcall(function() return (d :: any)[p] end) v = ok and show(v) or "ERROR"
					local k = c .. "." .. p out[k] = add(out[k] or 7, v) if detail and not log[k] then log[k] = v:sub(1, 90) end
				end
			end
			for k, v in {["@attributes"] = d:GetAttributes(), ["@tags"] = d:GetTags()} do if next(v) ~= nil then k = c .. "." .. k v = show(v) out[k] = add(out[k] or 7, v) if detail then log[k] = v:sub(1, 900) end end end
		end
	end
	out["#order"] = order return out, log
end
