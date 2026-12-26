-- What runs inside Studio: one text for all sides, so a value looks the same wherever it comes from. In the game it is a module under
-- each of our two scripts: they hold the agent's code alone, on its own lines, and share no global with us. SIDE:
--   Edit    checks the spelling of all parts, runs the edit parts, plants the two scripts: one trip
--   Server  goes through the parts of the game in their order, and writes each answer into Studio's log
--   Client  runs a part when the server asks for it
-- `ours` in play.rs gives SIDE, N (the random word of this try), PARTS, KEEP, START (seconds for the players to come) and COUNT; INPUT and
-- `wait_for` come from input.luau, which stands in front of this text.
-- COUNT: so many players. ALONE (players=0): nobody joins. Edit itself then runs as the server, for a quarter of what a whole game costs.
-- PARTS: { n = its number, kind = "edit|server|client|wait|out", max = seconds, stand = it needs a character, try = go on after an error, measure = frame times, player = whose }
local HttpService, Players = game:GetService("HttpService"), game:GetService("Players")
local ALONE = COUNT == 0
local HOME = game:GetService("TestService") -- where our scripts live: games do not look there, and both sides run them there
local big = {} -- values of edit parts that do not fit into a script: an error for who asks for one, never something else in its place
local KIT = { F = {}, UNTIL = {}, INPUT = INPUT } -- all the agent's code can see of us: values, its parts, their `until`
-- Stands in for `settings` and `UserSettings` in the agent's code: they are one file for all Studios of this Windows user, the owner's too, and stay changed (F227).
function KIT.owners() error("these settings are the owner's own, in his Studio too, and would stay changed: a job may not use them", 2) end
KIT.R = setmetatable({}, { __index = function(_, n)
	return big[n] and error(`R[{n}] is too big to go from edit into the game: {big[n]} letters, a script takes 200,000`, 2)
end })
function KIT.big(n, letters) big[n] = letters end
local said, now = {}, 0 -- what the part that runs now has printed, and its number

-- Never a byte that is not UTF-8: Studio's link would not answer at all. Never a zero: it stands between our own words.
local function safe(s)
	s = string.gsub(s, "\0", "\\0")
	return utf8.len(s) and s or (string.gsub(s, "[\128-\255]", function(c) return string.format("\\x%02X", string.byte(c)) end))
end

local function words(v)
	local good, s = pcall(tostring, v)
	return safe(if good then s else `<its __tostring fails: {typeof(v)}>`)
end

-- An answer is there to be read: 60,000 letters of one thing are plenty. `of`: how many there were.
local function cut(s, of)
	local at = 60000
	if #s <= at and of == nil or of and of <= at then return s end
	while string.byte(s, at + 1) and bit32.band(string.byte(s, at + 1), 0xC0) == 0x80 do at -= 1 end -- not in the middle of a letter
	return `{string.sub(s, 1, at)}... (cut: the first {at} of {of or #s} letters)`
end

-- One value as JSON, and what JSON does not know in the game's own words. Tables that share tables would grow without end, so it stops
-- after `left` things.
local left = 0
local function show(v, seen)
	left -= 1
	local t = typeof(v)
	if t == "nil" then return "null" end
	if t == "boolean" or t == "number" then return tostring(v) end
	if t == "string" then return HttpService:JSONEncode(safe(v)) end
	if t == "Instance" then return HttpService:JSONEncode(safe(v:GetFullName())) end
	if t ~= "table" then return HttpService:JSONEncode(words(v)) end
	if seen[v] then return '"<itself>"' end
	seen[v] = true
	local out, count = {}, 0
	for _ in next, v do count += 1 end
	local list = count > 0
	for i = 1, count do list = list and rawget(v, i) ~= nil end
	for i = 1, if list then count else 0 do
		if left <= 0 then break end
		out[i] = show(rawget(v, i), seen)
	end
	for k, x in next, if list then {} else v do
		if left <= 0 then break end
		table.insert(out, HttpService:JSONEncode(if typeof(k) == "Instance" then safe(k:GetFullName()) else words(k)) .. ":" .. show(x, seen))
	end
	if not list then table.sort(out) end
	if #out < count then table.insert(out, "...") end
	seen[v] = nil
	return (if list then "[" else "{") .. table.concat(out, ",") .. (if list then "]" else "}")
end

local size = 0 -- letters in `said`, also those that were not kept
local function prints() return cut(table.concat(said, "\n"), size) end
function KIT.printer(n) -- what a part prints when it is long over is not the next one's: it stands in the log only
	return function(...)
		local out = table.pack(...)
		for i = 1, out.n do out[i] = words(out[i]) end
		local line = table.concat(out, " ")
		if n == now then
			if size <= 60000 then table.insert(said, line) end
			size += #line + 1
		end
		print(table.unpack(out, 1, out.n))
	end
end

-- What a part gives back, as the answer shows it: its prints, then its values. One text alone stands there as it is.
local function whole(v)
	local out = if #said > 0 then { prints() } else {}
	left = 20000
	if v.n == 1 and type(v[1]) == "string" and v[1] ~= "" then
		table.insert(out, cut(safe(v[1])))
	elseif v.n > 0 then
		local all = {}
		for i = 1, v.n do all[i] = show(v[i], {}) end
		table.insert(out, cut(table.concat(all, ", ")))
	end
	return table.concat(out, "\n")
end

-- A value on its way to another world: each table as its keys and its values, because Roblox drops the rest of a list with a hole and the
-- names in a list. `lost` counts what can not travel at all.
local lost, packed = 0, {}
local probe = SIDE == "Edit" and Instance.new("Folder") -- from Edit only what an attribute can hold goes into the game
local function pack(v, seen, deep)
	left -= 1
	local t = type(v)
	local fits = t ~= "function" and t ~= "thread" and left >= 0 and (t ~= "table" or not seen[v] and deep < 100)
	if fits and probe and t ~= "table" and typeof(v) ~= "Instance" then fits = pcall(probe.SetAttribute, probe, "R", v) end
	if not fits then
		lost += 1
		return nil
	end
	if t ~= "table" then return v end
	seen[v] = true
	local keys, values = {}, {}
	for k, x in next, v do
		local key, value = pack(k, seen, deep + 1), pack(x, seen, deep + 1)
		if key ~= nil and value ~= nil then
			table.insert(keys, key)
			table.insert(values, value)
		end
		if left <= 0 then break end
	end
	seen[v] = nil
	return { n = #keys, k = keys, v = values }
end
local function unpacked(v)
	if type(v) ~= "table" then return v end
	local out = {}
	for i = 1, v.n do
		local k = unpacked(v.k[i])
		if k ~= nil then out[k] = unpacked(v.v[i]) end
	end
	return out
end

-- One answer as lines of the log. The log cuts a line at about 940 letters, so ours have 800; a sign that could break a line is `%0A`.
local function say(n, word, text)
	text = string.gsub(text, "[%%%c\127-\255]", function(c) return string.format("%%%02X", string.byte(c)) end)
	local of = math.max(1, math.ceil(#text / 800))
	for k = 1, of do
		print(`{N}|{n}|{word}|{k}|{of}|{string.sub(text, k * 800 - 799, k * 800)}`)
	end
end

function alive(how) say(0, "alive", how) end

-- Runs one part with its time limit: is it right, what it says. Its value is then R[n].
local function run(p)
	local over, good, text, met, why, thread = false, false, "", not KIT.UNTIL[p.n], nil, nil
	anew() -- the other side has had its part
	local before = stood
	table.clear(said)
	now, size = p.n, 0
	local frames = p.measure and INPUT.frames()
	local function code()
		while not met do
			local fine, v, more = pcall(KIT.UNTIL[p.n]) -- an error in it counts as not yet, and `onscreen` says why not
			met, why = fine and v, if fine then more else v
			if not met then task.wait(1 / 60) end -- in each of 240 frames a second a heavy look would hold up what it waits for
		end
		local v
		good, text = xpcall(function()
			v = table.pack(KIT.F[p.n]())
			if type(v[1]) == "table" and rawget(v[1], "ok") == false then error(v[1], 0) end -- so many checks end like this
			return whole(v)
		end, function(e)
			left = 20000
			local text = `{prints()}\0{cut(if type(e) == "string" then safe(e) else show(e, {}))}\0{cut(safe(debug.traceback(nil, 2)))}`
			return (string.gsub(text, "AssistantCommand:%d+", "kit's own line")) -- so Studio calls the trip into Edit
		end)
		if good and KEEP then
			KIT.R[p.n], left, lost = if v.n > 1 then v else v[1], 20000, 0
			packed[p.n] = pack(KIT.R[p.n], {}, 0)
			if lost > 0 then text = `(in other worlds R[{p.n}] lacks {lost} of its things: {if probe then "a kind that no attribute can hold" else "a function"}, a table inside itself or 100 deep, or more than 20,000 things)\n{text}` end
		end
		over = true
	end
	wait_for(p.max, function() -- what it does before its first wait counts, too
		thread = thread or task.spawn(code)
		return over
	end, 0)
	clock() -- its last frame, too: `alive` comes before how it ended
	local measured = frames and frames() -- also of a part that failed, or it would go on
	if over and good and measured then text ..= (if text == "" then "" else "\n") .. measured end
	if over then return good, text end
	pcall(task.cancel, thread)
	why = if why == nil then "" else ": " .. string.gsub(words(why), "^[^:]*:%d+: ", "")
	local more = if stood - before < 1 then "" else `, and Studio stood still for {(stood - before) // 1} s more`
	return false, prints() .. "\0" .. (if met then `not over after {p.max} s{more}` else `not true within {p.max} s{more}{why}`) .. "\0"
end

if SIDE == "Edit" then
	-- CHECK: { line, code } of every part. PLANT: { side, before, after }: between them comes a line with the values so far.
	-- `shared` lives as long as the place, and jobs empty it less often than `_G`: values for the next trip, and what `tidy` in studio.rs needs to use the place again.
	local was = shared.KIT or { web = HttpService.HttpEnabled, ours = {} }
	if not shared.KIT then
		function was.all() -- only what a place file holds: Studio's own services change by themselves
			local all = {}
			for _, s in string.split("Workspace Lighting MaterialService ReplicatedFirst ReplicatedStorage ServerScriptService ServerStorage SoundService StarterGui StarterPack StarterPlayer Teams TestService TextChatService", " ") do
				local service = game:FindService(s)
				local these = if service then service:GetDescendants() else {}
				table.move(these, 1, #these, #all + 1, all)
			end
			return all
		end
		was.before = #was.all()
		shared.KIT = was
		-- The editor turns its camera to `Focus` one frame after a part has set it, and keeps only the position: so `Focus` goes along (F323)
		local camera = workspace.CurrentCamera
		camera:GetPropertyChangedSignal("CFrame"):Connect(function() camera.Focus = camera.CFrame * CFrame.new(0, 0, -10) end)
	end
	local function refused(why) return HttpService:JSONEncode({ fail = why }) end
	-- With the server alone `IsClient` says yes, `loadstring` works and a script with RunContext Server stays still. What can be put right is
	-- put right just before the start, so a saved file keeps the owner's; what would notice the rest is refused.
	-- shortcut: it reads the words, so a name put together out of pieces ("Is" .. "Client") passes
	local function right(source)
		if string.find(source, "IsClient", 1, true) then
			source = string.gsub(source, ":%s*IsClient%s*%(%s*%)", ':IsA("")') -- no, as on every server, and on the same line
			if string.find(source, "[%.:\"']%s*IsClient%f[^%w_]") then return source, "would take the player's road: it asks IsClient" end
		end
		return source, if string.find(source, "loadstring", 1, true) and string.find(source, "%f[%w_]loadstring%f[^%w_]") then "would find a loadstring that works, a game has none" else nil
	end
	local function notices()
		local still = {}
		local function no(who, why) return refused(`with the server alone {who} {why}. Right: leave out players=0`) end
		for _, p in PLANT do
			local source, why = right(p[3])
			if why then return no("a server part of this job", why) end
			p[3] = source
		end
		for _, s in was.all() do
			if not s:IsA("LuaSourceContainer") or s:IsA("LocalScript") or table.find(was.ours, s) then continue end
			local context = s:IsA("Script") and s.RunContext
			if context == Enum.RunContext.Client then continue end
			local had = s.Source
			local source, why = right(had)
			if source ~= had then table.insert(still, { s, "Source", source }) end
			if context == Enum.RunContext.Server then
				if s:IsDescendantOf(workspace) or s:FindFirstAncestorOfClass("ServerScriptService") or s:FindFirstAncestorOfClass("ServerStorage") then
					table.insert(still, { s, "RunContext", Enum.RunContext.Legacy })
				elseif s.Enabled then
					why = "would not start: its RunContext is Server and it is not in ServerScriptService"
				end
			end
			if why then return no(safe(s:GetFullName()), why) end
		end
		for _, c in still do c[1][c[2]] = c[3] end
		return nil
	end
	local function plant(side, before, after)
		local s, n, lines, room = Instance.new("Script"), 0, {}, 199000 - #before - #after -- a script takes 200,000 letters
		local function code(v) -- a value as code of that script: numbers, colours and paths of things survive only as attributes
			if type(v) == "string" and #v < 1000 then return '"' .. string.gsub(v, "[^%w ]", function(c) return string.format("\\%03d", string.byte(c)) end) .. '"' end
			if type(v) == "boolean" then return tostring(v) end
			if type(v) == "number" and v - v == 0 then return string.format("%.17g", v) end
			if type(v) == "table" then
				local out = {}
				for k, x in v do table.insert(out, `[{code(k)}]={code(x)}`) end
				return "{" .. table.concat(out, ",") .. "}"
			end
			n += 1
			if typeof(v) == "Instance" then
				local o = Instance.new("ObjectValue")
				o.Name, o.Value, o.Parent = "R" .. n, v, s
				return `script.R{n}.Value`
			end
			s:SetAttribute("R" .. n, v)
			return `script:GetAttribute("R{n}")`
		end
		for i, v in packed do
			local line = `KIT.R[{i}]={code(unpacked(v))} `
			if #line > room then line = `KIT.big({i},{#line}) ` end
			room -= #line
			table.insert(lines, line)
		end
		s.Name, s.RunContext, s.Source = N .. side, Enum.RunContext[if ALONE then "Legacy" else side], before .. table.concat(lines) .. after
		local ours = Instance.new("ModuleScript")
		ours.Name, ours.Source, ours.Parent = "Ours", OURS, s
		s.Parent = if ALONE then game:GetService("ServerScriptService") else HOME
		table.insert(was.ours, s)
	end
	if was.n ~= N then was.n, was.R, was.packed = N, KIT.R, packed end
	KIT.R, packed = was.R, was.packed
	for _, c in CHECK do
		local _, wrong = loadstring(string.rep("\n", c[1]) .. c[2], N)
		if wrong then return HttpService:JSONEncode({ spelling = safe(wrong) }) end
	end
	for _, p in PARTS do
		KIT.F[p.n] = loadstring(`local R, print, settings, UserSettings = ... return function(...) {string.rep("\n", p.line - 1)}{p.code}\nend`, N)(KIT.R, KIT.printer(p.n), KIT.owners, KIT.owners)
		say(p.n, "begins", "")
		local good, text = run(p)
		say(p.n, if good then "good" else "bad", text)
		if not good and not p.try then return "{}" end
	end
	if SAVE then
		for _, x in was.all() do
			if not x.Archivable then return refused(`{safe(x:GetFullName())} would be missing from the saved file: its Archivable is false. Right: set it to true, or destroy it in the edit part`) end
		end
		Instance.new("Folder", workspace):Destroy() -- else a change of attributes only is not written (F114)
	end
	if #PLANT == 0 then return "{}" end
	HttpService.HttpEnabled = WEB -- a copy never reaches the web (F240); saved before, so the file keeps its own
	local no = ALONE and notices()
	if no then return no end
	for _, p in PLANT do plant(table.unpack(p)) end
	if ALONE then game:GetService("RunService"):Run() end
	return "{}"
end

if SIDE == "Client" then
	function KIT.go()
		local ask = HOME:WaitForChild(N .. "ask")
		function alive(how) task.spawn(pcall, ask.InvokeServer, ask, how) end
		if not game:IsLoaded() then game.Loaded:Wait() end
		anew() -- a big game takes its time to load
		-- A window is 1 x 1 until Studio has drawn it (F257), and a menu game has no character to wait for
		wait_for(10, function() return workspace.CurrentCamera and workspace.CurrentCamera.ViewportSize.X > 1 end)
		ask.OnClientInvoke = function(p, values)
			late = math.max(late, 0)
			for k, v in values do KIT.R[tonumber(k)] = unpacked(v) end
			local good, text = run(p)
			return good, text, packed[p.n]
		end
	end
	return KIT
end

function KIT.go()
	local ask, lives = Instance.new("RemoteFunction"), false
	function ask.OnServerInvoke(_, how) -- the player's side is `alive`
		lives = true
		alive(how)
	end
	ask.Name, ask.Parent = N .. "ask", HOME
	-- One player has the owner's name; more are Player1, Player2 in any order
	local function player(p) return if COUNT > 1 then Players:FindFirstChild("Player" .. p.player) else Players:GetPlayers()[1] end
	if COUNT == 1 then -- his name is the account's: `play.rs` takes it out of all that is said, also when the game throws him out at once
		local function is(p) say(0, "player", p.Name) end
		for _, p in Players:GetPlayers() do is(p) end
		Players.PlayerAdded:Connect(is)
	end
	if not wait_for(START, function() return #Players:GetPlayers() >= COUNT end) then return say(0, "nobody", "") end
	local stands = Players.CharacterAutoLoads and not ALONE
	for _, p in PARTS do
		if p.stand and stands then -- a game may spawn nobody, for ever: that is asked for once
			stands = wait_for(5, function() local me = player(p) return me and me.Character and me.Character:IsDescendantOf(workspace) end)
		end
		late = math.max(late, 0)
		say(p.n, "begins", "")
		local good, text = true, ""
		if p.kind == "server" then
			good, text = run(p)
		elseif p.kind == "wait" then
			pass(math.max(p.seconds, 0.001)) -- one frame at least: `--@ game` alone waits 0 s
		elseif p.kind == "client" then
			local got
			task.spawn(function()
				local values = {}
				for k, v in packed do values[tostring(k)] = v end
				got = table.pack(pcall(ask.InvokeClient, ask, player(p), p, values))
			end)
			repeat lives = false until not wait_for(p.max + 10, function() return got or lives end) or got
			if not got then
				good, text = false, "\0the player's side does not answer any more: its code runs for ever without a task.wait(), or the game sent it something very big (a script of 27 MB cuts it off from the server)\0"
			elseif not got[1] then
				good, text = false, "\0the player's side broke off: " .. safe(tostring(got[2])) .. "\0"
			else
				good, text = got[2], got[3]
				KIT.R[p.n], packed[p.n] = unpacked(got[4]), got[4]
			end
		else -- a picture, a tool of Studio: kit does it from outside, and says when it is over
			while script:GetAttribute("over") ~= p.n do script:GetAttributeChangedSignal("over"):Wait() end
			anew()
			continue
		end
		say(p.n, if good then "good" else "bad", text)
		if not good and not p.try then return end
	end
end
return KIT
