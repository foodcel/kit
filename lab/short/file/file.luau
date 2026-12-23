-- The file's side. usage: lune run file.luau -- <place> <job.json> <out.json>    job: {pieces, mode = "plain"|"guard", print, save}
local fs, serde, R, luau, process = require("@lune/fs"), require("@lune/serde"), require("@lune/roblox"), require("@lune/luau"), require("@lune/process")
local a = process.args local place, job, target = a[#a - 2], serde.decode("json", fs.readFile(a[#a - 1])), a[#a]
local here = job.here local showSource, printSource = fs.readFile(here .. "show.luau"), fs.readFile(here .. "print.luau")
local clock = {start = os.clock()} local bytes = fs.readFile(place) clock.read = os.clock() - clock.start
local guard = require("./guard") local out = {values = {}, clock = clock}
local function plain(g)      -- what a tool without a guard would do: Lune's own objects, everything open
	local env = {game = g, workspace = g:GetService("Workspace"), typeof = typeof, task = require("@lune/task")}
	for _, k in {"Instance", "Enum", "Vector3", "Vector2", "CFrame", "Color3", "UDim2", "UDim", "BrickColor", "Font", "Rect", "NumberRange", "NumberSequence", "ColorSequence", "PhysicalProperties"} do env[k] = (R :: any)[k] end
	return env
end
local function load(code, env, name, inject) return luau.load(luau.compile(code), {debugName = name, environment = env, injectGlobals = inject}) end
for i, code in job.pieces or {} do
	local t = os.clock() local g = R.deserializePlace(bytes) clock.parse = os.clock() - t
	t = os.clock()
	local log = {} local ok, e = pcall(function()
		local env = if job.mode == "guard" then guard(R, g, fs.readFile(here .. "names.txt")) else plain(g)
		local show = load(showSource, env, "=show", job.mode ~= "guard")()
		env.print = function(...) local t = {...} for k, v in t do t[k] = tostring(v) end table.insert(log, table.concat(t, " ")) end
		local r = table.pack(load(code, env, "=edit", job.mode ~= "guard")()) for k = 1, r.n do table.insert(log, show(r[k])) end
	end)
	out.values[i] = ok and table.concat(log, " | ") or "REFUSED " .. tostring(e):gsub("%[Stack Begin%].*", ""):gsub("%s+", " ")
	clock.answer = os.clock() - t
	if job.save then t = os.clock() local b = R.serializePlace(g) clock.make = os.clock() - t t = os.clock() fs.writeFile(job.save, b) clock.write = os.clock() - t end
end
if job.print then
	local g = R.deserializePlace(bytes) local db, memo = R.getReflectionDatabase(), {}
	local function props(c) if not memo[c] then local t, k = {}, c while k do local x = db:GetClass(k) if not x then break end for p in x.Properties do table.insert(t, p) end k = if x.Superclass ~= k then x.Superclass else nil end memo[c] = t end return memo[c] end
	local env = plain(g) out.print, out.detail = load(printSource, env, "=print", true)()(props, load(showSource, env, "=show", true)(), true)
	out.isa = {} for _, d in g:GetDescendants() do if not out.isa[d.ClassName] then local t = {} for _, c in db:GetClassNames() do if d:IsA(c) then table.insert(t, c) end end table.sort(t) out.isa[d.ClassName] = table.concat(t, " ") end end
	out.enums = {} for _, e in db:GetEnumNames() do for n, v in db:GetEnum(e).Items do out.enums["Enum." .. e .. "." .. n] = v end end
end
clock.total = os.clock() - clock.start fs.writeFile(target, serde.encode("json", out))
