-- What runs inside Studio. kit sends it into Edit, and plants it as one script on the server and one on the client; it is the same
-- text, so a value looks the same wherever it comes from. `SIDE, N, PARTS, KEEP` stand before it, the agent's code behind it.
--   Edit    checks the spelling of all parts, runs the edit parts, plants the two scripts: one trip
--   Server  goes through the parts of the game in their order, and writes each answer into Studio's log
--   Client  runs a part when the server asks for it
-- PARTS: { n = its number, kind = "edit|server|client|wait|out", max = seconds, stand = it needs a character, try = go on after an error, measure = frame times }
local HttpService, Players = game:GetService("HttpService"), game:GetService("Players")
local HOME = game:GetService("TestService") -- where our scripts live: games do not look there, and both sides run them there
local KIT = { R = {}, F = {}, UNTIL = {}, INPUT = INPUT } -- all the agent's code can see of us: values, its parts, their `until`
local said = {} -- what the part that runs now has printed

-- Never a byte that is not UTF-8: Studio's link would not answer at all.
local function safe(s)
	return utf8.len(s) and s or (string.gsub(s, "[\128-\255]", function(c) return string.format("\\x%02X", string.byte(c)) end))
end

-- One value as JSON, and what JSON does not know in the game's own words.
local function show(v, seen)
	local t = typeof(v)
	if t == "nil" then return "null" end
	if t == "boolean" or t == "number" then return tostring(v) end
	if t == "string" then return HttpService:JSONEncode(safe(v)) end
	if t == "Instance" then return HttpService:JSONEncode(safe(v:GetFullName())) end
	if t ~= "table" then return HttpService:JSONEncode(safe(tostring(v))) end
	if seen[v] then return '"<itself>"' end
	seen[v] = true
	local out, count = {}, 0
	for _ in next, v do count += 1 end
	local list = count > 0 and count == rawlen(v)
	for i, x in next, v do
		local key = typeof(i) == "Instance" and i:GetFullName() or tostring(i)
		out[if list then i else #out + 1] = (if list then "" else HttpService:JSONEncode(safe(key)) .. ":") .. show(x, seen)
	end
	if not list then table.sort(out) end
	seen[v] = nil
	return (if list then "[" else "{") .. table.concat(out, ",") .. (if list then "]" else "}")
end

-- What a part gives back, as the answer shows it: its prints, then its values. One text alone stands there as it is.
local function whole(v)
	local out = table.clone(said)
	if v.n == 1 and type(v[1]) == "string" then
		table.insert(out, safe(v[1]))
	elseif v.n > 0 then
		local all = {}
		for i = 1, v.n do all[i] = show(v[i], {}) end
		table.insert(out, table.concat(all, ", "))
	end
	return table.concat(out, "\n")
end

-- A copy that may travel between server and client: no function, no table inside itself, no mixed keys.
local function carry(v, seen)
	local t = type(v)
	if t == "function" or t == "thread" or t == "table" and seen[v] then return nil end
	if t ~= "table" then return v end
	seen[v] = true
	local out, list = {}, rawlen(v) > 0
	for k, x in next, v do
		if list then k = type(k) == "number" and k or nil elseif type(k) ~= "string" then k = tostring(k) end
		if k ~= nil then out[k] = carry(x, seen) end
	end
	seen[v] = nil
	return out
end

function KIT.print(...)
	local out = table.pack(...)
	for i = 1, out.n do out[i] = safe(tostring(out[i])) end
	table.insert(said, table.concat(out, " "))
	print(table.unpack(out, 1, out.n))
end

-- Runs one part with its time limit: is it right, what it says. Its value is then R[n].
local function run(p)
	local began, over, good, text, met = os.clock(), false, false, "", not KIT.UNTIL[p.n]
	table.clear(said)
	local frames = p.measure and INPUT.frames()
	local thread = task.spawn(function()
		while not met do
			local fine, v = pcall(KIT.UNTIL[p.n]) -- an error in it counts as not yet
			met = fine and v
			if not met then task.wait() end
		end
		local v
		good, text = xpcall(function()
			v = table.pack(KIT.F[p.n]())
			return whole(v)
		end, function(e)
			return table.concat(said, "\n") .. "\0" .. (if type(e) == "string" then safe(e) else show(e, {})) .. "\0" .. safe(debug.traceback(nil, 2))
		end)
		if good and KEEP then KIT.R[p.n] = if v.n > 1 then v else v[1] end
		over = true
	end)
	while not over and os.clock() - began < p.max do task.wait() end
	if over then return good, if frames and good then `{text}\n{frames()}` else text end
	pcall(task.cancel, thread)
	return false, table.concat(said, "\n") .. "\0" .. (if met then `not over after {p.max} s` else `not true within {p.max} s`) .. "\0"
end

if SIDE == "Edit" then
	-- CHECK: { line, code } of every part. PLANT: { side, before, after }: between them comes a line with the values so far.
	-- `_G` lives as long as the place: values for the next trip, and what `tidy` in studio.rs needs to use the place again.
	local was = _G.KIT or { web = HttpService.HttpEnabled, ours = {} }
	if not _G.KIT then
		function was.count() -- only what a place file holds: Studio's own services change by themselves
			local n = 0
			for _, s in string.split("Workspace Lighting MaterialService ReplicatedFirst ReplicatedStorage ServerScriptService ServerStorage SoundService StarterGui StarterPack StarterPlayer Teams TestService TextChatService", " ") do
				local service = game:FindService(s)
				n += if service then #service:GetDescendants() else 0
			end
			return n
		end
		was.before = was.count()
		_G.KIT = was
	end
	local function plant(side, before, after)
		local s, n, lines = Instance.new("Script"), 0, {}
		local function say(v) -- a value as code of that script: numbers, colours and paths of things survive only as attributes
			if type(v) == "table" then
				local out = {}
				for k, x in v do table.insert(out, `[{say(k)}]={say(x)}`) end
				return "{" .. table.concat(out, ",") .. "}"
			end
			n += 1
			if typeof(v) == "Instance" then
				local o = Instance.new("ObjectValue")
				o.Name, o.Value, o.Parent = "R" .. n, v, s
				return `script.R{n}.Value`
			end
			return if pcall(s.SetAttribute, s, "R" .. n, v) then `script:GetAttribute("R{n}")` else "nil"
		end
		for i, v in KIT.R do table.insert(lines, `KIT.R[{i}]={say(carry(v, {}))} `) end
		s.Name, s.RunContext, s.Source = N .. side, Enum.RunContext[side], before .. table.concat(lines) .. after
		s.Parent = HOME
		table.insert(was.ours, s)
	end
	if was.n ~= N then was.n, was.R = N, KIT.R end
	KIT.R = was.R
	for _, c in CHECK do
		local _, wrong = loadstring(string.rep("\n", c[1]) .. c[2], N)
		if wrong then return HttpService:JSONEncode({ spelling = safe(wrong) }) end
	end
	local out = {}
	for _, p in PARTS do
		local code = loadstring("local R, print = ... " .. string.rep("\n", p.line) .. p.code, N)
		KIT.F[p.n] = function() return code(KIT.R, KIT.print) end
		local began = os.clock()
		local good, text = run(p)
		table.insert(out, { n = p.n, good = good, text = text, ms = math.round((os.clock() - began) * 1000) })
		if not good and not p.try then return HttpService:JSONEncode({ out = out }) end
	end
	if SAVE then Instance.new("Folder", workspace):Destroy() end -- else a change of attributes only is not written (F114)
	if #PLANT > 0 then HttpService.HttpEnabled = WEB end -- a copy never reaches the web (F240); saved before, so the file keeps its own
	for _, p in PLANT do plant(table.unpack(p)) end
	return HttpService:JSONEncode({ out = out })
end

if SIDE == "Client" then
	function KIT.go()
		local ask = HOME:WaitForChild(N .. "ask")
		if not game:IsLoaded() then game.Loaded:Wait() end
		local by = {}
		for _, p in PARTS do by[p.n] = p end
		ask.OnClientInvoke = function(n, values)
			for k, v in values do KIT.R[tonumber(k)] = v end
			local good, text = run(by[n])
			return good, text, carry(KIT.R[n], {})
		end
	end
	return KIT
end

-- One answer as lines of the log. The log cuts a line at about 940 letters, so ours have 800; a sign that could break a line is `%0A`.
local function say(n, word, text)
	text = string.gsub(text, "[%%%c\127-\255]", function(c) return string.format("%%%02X", string.byte(c)) end)
	local of = math.max(1, math.ceil(#text / 800))
	for k = 1, of do
		print(`{N}|{n}|{word}|{k}|{of}|{string.sub(text, k * 800 - 799, k * 800)}`)
	end
end

function KIT.go()
	local ask = Instance.new("RemoteFunction")
	ask.Name, ask.Parent = N .. "ask", HOME
	local function wait(seconds, f)
		local began = os.clock()
		while not f() and os.clock() - began < seconds do task.wait() end
		return f()
	end
	local function player() return Players:GetPlayers()[1] end
	if not wait(30, player) then return say(0, "nobody", "") end
	local stands = Players.CharacterAutoLoads
	for _, p in PARTS do
		if p.stand and stands then -- a game may spawn nobody, for ever: that is asked for once
			stands = wait(5, function() local me = player() return me and me.Character and me.Character:IsDescendantOf(workspace) end)
		end
		say(p.n, "begins", "")
		local good, text = true, ""
		if p.kind == "server" then
			good, text = run(p)
		elseif p.kind == "wait" then
			task.wait(p.seconds)
		elseif p.kind == "client" then
			local got
			task.spawn(function()
				local values = {}
				for k, v in KIT.R do values[tostring(k)] = carry(v, {}) end
				got = table.pack(pcall(ask.InvokeClient, ask, player(), p.n, values))
			end)
			if not wait(p.max + 10, function() return got end) then
				good, text = false, "\0the player's side does not answer any more: does its code run for ever without a task.wait()?\0"
			elseif not got[1] then
				good, text = false, "\0the player's side broke off: " .. safe(tostring(got[2])) .. "\0"
			else
				good, text = got[2], got[3]
				KIT.R[p.n] = got[4]
			end
		else -- a picture, a tool of Studio: kit does it from outside, and says when it is over
			while script:GetAttribute("over") ~= p.n do script:GetAttributeChangedSignal("over"):Wait() end
			continue
		end
		say(p.n, if good then "good" else "bad", text)
		if not good and not p.try then return end
	end
end
return KIT
