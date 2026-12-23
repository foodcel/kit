-- The guard: code sees only what is proven to be the same in Studio. Everything else is an error, and an error means: ask Studio.
-- Code cannot catch the error (no pcall, no coroutine), so a refusal can never turn into an answer.
-- guard(R, game, names) = the world for the code. names = every member name Studio knows, one per line (names.txt, from Roblox's public API dump of the current Studio; deprecated names are in it too).
local function set(s) local t = {} for w in s:gmatch("%S+") do t[w] = true end return t end
local ROOTS = set "Workspace Lighting ReplicatedFirst ReplicatedStorage ServerScriptService ServerStorage StarterGui StarterPack StarterPlayer SoundService Teams"
local NEEDS = {Workspace = {"Terrain", "Camera"}, StarterPlayer = {"StarterPlayerScripts", "StarterCharacterScripts"}}      -- Studio adds these to a file without them
local PART = "Size CFrame Position Color Material Transparency Reflectance Anchored CanCollide CanTouch CanQuery CastShadow Massless Locked CollisionGroup"
local GUI = "Position Size AnchorPoint Visible ZIndex LayoutOrder BackgroundColor3 BackgroundTransparency"
local TEXT = GUI .. " Text TextColor3 TextSize RichText TextWrapped TextScaled"
local VALUE = "Value"
local READ = {
	Part = PART .. " Shape", WedgePart = PART, SpawnLocation = PART, MeshPart = "Size Transparency Anchored CanCollide", Model = "PrimaryPart", Attachment = "Position CFrame",
	Script = "Source RunContext", LocalScript = "Source", ModuleScript = "Source", ScreenGui = "Enabled ResetOnSpawn DisplayOrder", Frame = GUI, TextLabel = TEXT, TextButton = TEXT, ImageLabel = GUI,
	StringValue = VALUE, NumberValue = VALUE, IntValue = VALUE, BoolValue = VALUE, ObjectValue = VALUE, Vector3Value = VALUE, Color3Value = VALUE, CFrameValue = VALUE, PointLight = "Brightness Range Color Enabled Shadows"}
local function flag(v) return type(v) == "boolean" end
local function text(v) return type(v) == "string" and #v < 100000 and utf8.len(v) ~= nil and not v:find("[%z\r]") end
local WRITE = {Name = function(v) return text(v) and #v <= 100 end, Source = text, Text = text, Anchored = flag, CanCollide = flag, CanTouch = flag, CanQuery = flag, CastShadow = flag, Visible = flag,
	Transparency = function(v) return type(v) == "number" and v >= 0 and v <= 1 end}

return function(R, dom, names)
	local kind, raw, seen, enums = {}, {}, {}, {}      -- our stand-in -> its type, the real thing; id -> stand-in
	local known, db, methods, classes = set(names), R.getReflectionDatabase(), {}, {}
	for class, s in READ do READ[class] = type(s) == "string" and set(s) or s end
	local function refuse(why) error("not on the file: " .. tostring(why), 0) end
	local function class(c) if classes[c] == nil then classes[c] = db:GetClass(c) ~= nil end if not classes[c] then refuse(c) end end
	local function box(typ, thing, index, str, write, eq)
		local p = newproxy(true) local m = getmetatable(p) kind[p], raw[p] = typ, thing
		m.__index = index m.__newindex = write m.__tostring = str m.__eq = eq m.__metatable = "The metatable is locked" return p
	end
	local function struct(typ, fields, str)      -- a value like Color3: fixed fields, equal when all fields are
		return box(typ, fields, function(_, k) local v = fields[k] if v == nil then refuse(typ .. "." .. tostring(k)) end return v end, str or function() refuse(typ .. " as text") end, nil, methods.same)
	end
	function methods.same(a, b) if kind[a] ~= kind[b] then return false end for k, v in raw[a] do if type(v) ~= "function" and raw[b][k] ~= v then return false end end return true end
	local wrap
	local function item(e)
		local s = tostring(e) if not enums[s] then enums[s] = struct("EnumItem", {Name = e.Name, Value = e.Value}, function() return s end) end return enums[s]
	end
	-- shared by all objects: one function each, not one per object
	local none = {}
	local function index(self, k)
		local i = raw[self] local name = i.ClassName local read = READ[name] or none
		if type(k) ~= "string" then refuse(k) end
		if k == "ClassName" then return name elseif k == "Name" then return i.Name elseif k == "Parent" then return wrap(i.Parent) end
		if methods[k] and k ~= "same" then return methods[k] end
		if k == "Position" and read.CFrame then return wrap(i.CFrame.Position) end
		if read[k] then return wrap(i[k]) end
		if known[k] then refuse(name .. "." .. k) end
		return wrap(i:FindFirstChild(k) or refuse(k))
	end
	local function label(self) return raw[self].Name end
	local function write(self, k, v)
		local i = raw[self] local name = i.ClassName
		if not (k == "Name" and i.Parent ~= dom or READ[name] and READ[name][k]) or not WRITE[k] or not WRITE[k](v) then refuse("set " .. name .. "." .. tostring(k)) end i[k] = v
	end
	local function object(i)
		local id = i:GetDebugId() if seen[id] then return seen[id] end
		local name, top = i.ClassName, i.Parent == dom
		if i == dom then
			seen[id] = box("Instance", i, function(_, k)
				if k == "GetService" or k == "FindService" then return function(_, n) if not ROOTS[n] then refuse(n) end return object(dom:FindService(n) or refuse(n)) end end
				if k == "ClassName" then return name elseif k == "Parent" then return nil end
				if not ROOTS[k] then refuse(k) end return object(dom:FindFirstChildOfClass(k) or refuse(k))
			end, function() refuse("the name of the game") end)
			return seen[id]
		end
		if top and not ROOTS[name] then refuse(name) end class(name)
		for _, c in top and NEEDS[name] or {} do if not i:FindFirstChildOfClass(c) then refuse(name .. " without " .. c) end end
		seen[id] = box("Instance", i, index, label, write) return seen[id]
	end
	function wrap(v)
		local t = typeof(v)
		if t == "nil" or t == "number" or t == "string" or t == "boolean" then return v
		elseif t == "Instance" then return object(v)
		elseif t == "EnumItem" then return item(v)
		elseif t == "Vector3" then return vector.create(v.X, v.Y, v.Z)
		elseif t == "Color3" then return struct(t, {R = v.R, G = v.G, B = v.B})
		elseif t == "Vector2" then return struct(t, {X = v.X, Y = v.Y})
		elseif t == "UDim" then return struct(t, {Scale = v.Scale, Offset = v.Offset})
		elseif t == "UDim2" then return struct(t, {X = wrap(v.X), Y = wrap(v.Y)})
		elseif t == "CFrame" then local c = {v:GetComponents()} return struct(t, {Position = wrap(v.Position), X = v.X, Y = v.Y, Z = v.Z, GetComponents = function() return table.unpack(c) end})
		elseif t == "table" then local o = {} for k, x in v do o[k] = wrap(x) end return o end
		return refuse(t)
	end
	-- "s" = a text is needed, "b" = true, false or nothing, "i" = an object
	local function method(name, args, check)
		methods[name] = function(self, ...)
			local i, a, n = raw[self], {...}, select("#", ...) if kind[self] ~= "Instance" or i == dom or n > #args then refuse(name) end
			for k = 1, #args do
				local want, v = args:sub(k, k), a[k]
				if want == "s" and type(v) ~= "string" or want == "b" and v ~= nil and type(v) ~= "boolean" then refuse(name) end
				if want == "i" then a[k] = kind[v] == "Instance" and raw[v] or refuse(name) end
			end
			if check then check(a[1]) end return wrap(i[name](i, table.unpack(a, 1, n)))
		end
	end
	for _, n in {"GetChildren", "GetFullName", "GetAttributes", "GetTags"} do method(n, "") end
	for _, n in {"GetAttribute", "HasTag", "FindFirstAncestor"} do method(n, "s") end
	for _, n in {"IsA", "FindFirstChildOfClass", "FindFirstAncestorOfClass", "FindFirstAncestorWhichIsA"} do method(n, "s", class) end
	function methods.GetDescendants(self, ...)      -- Lune walks a tree in another order than Studio, so the walk is ours: a child, then all below it
		local o = {} if kind[self] ~= "Instance" or raw[self] == dom or select("#", ...) > 0 then refuse("GetDescendants") end
		local function walk(i) for _, c in i:GetChildren() do table.insert(o, object(c)) walk(c) end end walk(raw[self]) return o
	end
	method("FindFirstChild", "sb") method("FindFirstChildWhichIsA", "sb", class) method("IsDescendantOf", "i") method("IsAncestorOf", "i")

	local function numbers(make, max) return function(...) local n = select("#", ...) if n > max then refuse("numbers") end for _, v in {...} do if type(v) ~= "number" then refuse("numbers") end end return wrap(make(...)) end end
	local env = {game = object(dom), typeof = function(v) return kind[v] or typeof(v) == "vector" and "Vector3" or typeof(v) end, type = function(v) return kind[v] and "userdata" or type(v) end,
		Vector3 = {new = function(x: number?, y: number?, z: number?) for _, v in {x, y, z} do if type(v) ~= "number" then refuse("Vector3.new") end end return vector.create(x or 0, y or 0, z or 0) end, zero = vector.zero, one = vector.one}, Color3 = {new = numbers(R.Color3.new, 3), fromRGB = numbers(R.Color3.fromRGB, 3)},
		Enum = box("Enums", {}, function(_, e) return box("Enum", {}, function(_, n) return item(R.Enum[e][n]) end) end)}
	for _, k in {"string", "table", "math", "bit32", "utf8", "buffer", "vector", "tostring", "tonumber", "ipairs", "pairs", "next", "select", "unpack", "error", "assert"} do env[k] = (getfenv() :: any)[k] end
	local w = dom:FindService("Workspace")
	return setmetatable(env, {__index = function(_, k) if k == "workspace" then return object(w) end return refuse(k) end})
end
