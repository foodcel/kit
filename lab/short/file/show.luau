-- One text for any value, the same way in both worlds. Exact on purpose: numbers with 17 digits, so a rounding that differs is seen.
local function num(n) return n ~= n and "nan" or string.format("%.17g", n) end
local parts = {
	Vector3 = {"X", "Y", "Z"}, Vector2 = {"X", "Y"}, Color3 = {"R", "G", "B"}, UDim = {"Scale", "Offset"}, UDim2 = {"X", "Y"}, NumberRange = {"Min", "Max"}, Rect = {"Min", "Max"}, BrickColor = {"Name"},
	PhysicalProperties = {"Density", "Friction", "Elasticity", "FrictionWeight", "ElasticityWeight"}, Font = {"Family", "Weight", "Style"}, NumberSequence = {"Keypoints"}, ColorSequence = {"Keypoints"},
	NumberSequenceKeypoint = {"Time", "Value", "Envelope"}, ColorSequenceKeypoint = {"Time", "Value"}}
local function show(v, deep)
	local t = typeof(v)
	if t == "number" then return num(v)
	elseif t == "string" then return '"' .. v:gsub("[^\32-\126]", function(c) return "\\" .. c:byte() end) .. '"'
	elseif t == "Instance" then return v == game and "<game>" or "<" .. v.ClassName .. " " .. show(v:GetFullName()) .. ">"
	elseif t == "table" then
		if (deep or 0) > 5 then return "..." end
		local o = {} for k, x in v do table.insert(o, show(k, (deep or 0) + 1) .. "=" .. show(x, (deep or 0) + 1)) end
		table.sort(o) return "{" .. table.concat(o, ", ") .. "}"
	elseif t == "CFrame" then local o = {v:GetComponents()} for i, x in o do o[i] = num(x) end return "CFrame(" .. table.concat(o, ", ") .. ")"
	elseif parts[t] then local o = {} for i, k in parts[t] do o[i] = show(v[k], deep) end return t .. "(" .. table.concat(o, ", ") .. ")"
	end
	return tostring(v)
end
return show
