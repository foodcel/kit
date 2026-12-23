-- Studio's side. compare.py puts SHOW, PRINT and PIECES in front.
local Http, R = game:GetService("HttpService"), game:GetService("ReflectionService")
local out = {values = {}}
for i, code in Http:JSONDecode(PIECES) do
	local log, f, e = {}, loadstring(code, "=edit")
	if f then
		setfenv(f, setmetatable({print = function(...) local t = {...} for k, v in t do t[k] = tostring(v) end table.insert(log, table.concat(t, " ")) end}, {__index = getfenv(f)}))
		local r = table.pack(pcall(f)) local ok = r[1]
		if ok then for k = 2, r.n do table.insert(log, SHOW(r[k])) end out.values[i] = table.concat(log, " | ") else out.values[i] = "ERROR " .. tostring(r[2]) end
	else out.values[i] = "ERROR " .. tostring(e) end
end
local memo = {}
local function props(c) if not memo[c] then local t = {} for _, p in R:GetPropertiesOfClass(c) do table.insert(t, p.Name) end memo[c] = t end return memo[c] end
if WANT.print then out.print, out.detail = PRINT(props, SHOW, true) end
if WANT.api then
	local names, enums, isa = {}, {}, {}
	for _, c in R:GetClasses() do
		for _, f in {"GetPropertiesOfClass", "GetMethodsOfClass", "GetEventsOfClass", "GetCallbacksOfClass"} do local ok, l = pcall(R[f], R, c.Name) if ok then for _, m in l do names[m.Name] = true end end end
	end
	for _, e in Enum:GetEnums() do for _, i in e:GetEnumItems() do enums[tostring(i)] = i.Value end end
	for _, d in game:GetDescendants() do if not isa[d.ClassName] then local t = {} for _, c in R:GetClasses() do if d:IsA(c.Name) then table.insert(t, c.Name) end end table.sort(t) isa[d.ClassName] = table.concat(t, " ") end end
	local n = {} for k in names do table.insert(n, k) end table.sort(n) out.names, out.enums, out.isa = n, enums, isa
end
return Http:JSONEncode(out)
