-- Runs kit's real play.luau without Studio, for what is pure Luau: one part, put together as play.rs does it, in a small stand-in for the
-- game. usage: lune run lab/short/lie/offline.luau (from the root of the repo)
-- It proves what play.luau SAYS (its lines for the log). The step from there to `Dead` is one rule of play.rs: an error whose line is not
-- the agent's becomes `kit's own line`, and that is Dead; no word at all is Dead, too.
local fs, luau, task, serde, roblox = require("@lune/fs"), require("@lune/luau"), require("@lune/task"), require("@lune/serde"), require("@lune/roblox")
local INSIDE = fs.readFile("src/input.luau") .. fs.readFile("src/play.luau")
local OURS = "return function(SIDE, N, PARTS, KEEP, START, COUNT, script) " .. INSIDE .. "\nend"

local function world(heard)
	local signal = { Connect = function() return { Disconnect = function() end } end }
	local any = setmetatable({}, { __index = function() return signal end })
	local services = {
		HttpService = { HttpEnabled = false, JSONEncode = function(_, v) return serde.encode("json", v) end },
		Players = {
			CharacterAutoLoads = heard.spawns == true,
			GetPlayers = function() return heard.players or { {} } end,
			FindFirstChild = function(_, name)
				for _, p in heard.players or {} do if p.Name == name then return p end end
				return nil
			end,
		},
	}
	local game = {
		GetService = function(_, n) return services[n] or any end,
		FindService = function() return nil end,
	}
	local env = {
		game = game, workspace = { Name = "Workspace" }, script = {}, task = task, typeof = typeof, Enum = roblox.Enum, _G = {}, shared = {},
		Instance = { new = function(class)
			local o = { ClassName = class, Attributes = 0 }
			function o.SetAttribute(me) me.Attributes += 1 end
			function o.InvokeClient(_, who) return true, "played by " .. who.Name end
			if class == "Script" then heard.scripts = heard.scripts or {} table.insert(heard.scripts, o) end
			return o
		end },
		print = function(...) table.insert(heard, table.concat({ ... }, " ")) end,
	}
	function env.loadstring(code, name)
		local good, f = pcall(luau.load, code, { debugName = name, environment = env, injectGlobals = true, codegenEnabled = false })
		if good then return f end
		return nil, tostring(f)
	end
	return env
end

local function short(s) return #s > 170 and string.sub(s, 1, 170) .. "..." or s end
local function report(title, heard)
	print("\n" .. title)
	if #heard == 0 then print("   SILENCE: kit's script never says a word") end
	for _, l in ipairs(heard) do
		local n, word, k, of, text = string.match(l, "^KITab|(%d+)|(%a+)|(%d+)|(%d+)|(.*)$")
		if word and word ~= "begins" and k == "1" then
			text = string.gsub(text, "%%(%x%x)", function(h) return string.char(tonumber(h, 16) :: number) end)
			local shown = string.gsub(string.gsub(text, "%z", "  <0>  "), "\n", " / ")
			-- The agent's lines stand behind ours: with their own number, as play.rs shows them
			shown = string.gsub(shown, '%[string "KITabServer"%]:(%d+)', "<his line %1>")
			shown = string.gsub(shown, '%[string "KITabServer.Ours"%]:(%d+)', "<KIT'S OWN LINE %1>")
			print(`   part {n} {word} {k}/{of}: {short(shown)}`)
		elseif not word then -- not a line of ours
			print("   kit's script breaks off: " .. short(l))
		end
	end
end

local function server(title, codes, keep)
	local list, after, line = {}, "", 0
	for n, code in codes do
		table.insert(list, `\{n={n},kind="server",max=3,seconds=0,stand=false,try=true,measure=false}`)
		after ..= `\ndo local print = KIT.printer({n}) KIT.F[{n}] = function(...) {code}\nend end `
		local _, count = string.gsub(after, "\n", "")
		line = count
	end
	local text = `local KIT = require(script:WaitForChild("Ours"))("Server", "KITab", \{{table.concat(list, ",")}}, {keep == true}, 15, 1, script) local R, onscreen = KIT.R, KIT.INPUT.onscreen ` .. after .. "\nKIT.go()"
	local heard = {}
	local env, apart = world(heard), world(heard) -- a module has globals of its own
	env.script = { WaitForChild = function() return "Ours" end }
	env.require = function() return assert(apart.loadstring(OURS, "KITabServer.Ours"))() end
	local f, wrong = env.loadstring(text, "KITabServer")
	if not f then
		heard[1] = "the planted script does not compile: " .. (wrong or "")
	else
		local good, e = pcall(f)
		if not good then table.insert(heard, tostring(e)) end
	end
	report(title, heard)
end

local function edit(title, code, plant)
	local text = `local SIDE, N, PARTS, KEEP, COUNT, CHECK, PLANT, SAVE, WEB, OURS = "Edit", "KITab", \{\{n=1,max=3,line=1,try=false,code={string.format("%q", code)}}}, true, 1, \{\{0,{string.format("%q", code)}}}, \{{if plant then '{"Server","' .. string.rep("-", 28000) .. '",""}' else ""}}, false, false, "ours"\n{INSIDE}`
	local heard = {}
	local env = world(heard)
	local f, wrong = env.loadstring(text, "=AssistantCommand") -- as Studio names it
	assert(f, wrong)
	local good, e = pcall(f)
	if not good then
		table.insert(heard, tostring(e))
	elseif e ~= "{}" then
		table.insert(heard, "the trip answers: " .. tostring(e))
	end
	report(title, heard)
	for _, s in heard.scripts or {} do
		if s.Source ~= "ours" then
			local line = string.sub(s.Source, 28001)
			print(`   planted, {s.Attributes} attributes: {short(line)}`)
			print("   does it compile? " .. short(tostring(select(2, pcall(luau.compile, s.Source)))))
		end
	end
end

local names = {}
for i = 1, 199 do names[i] = "a" .. i end

server("control: an error at the first line => his line 2", { 'error("boom")' })
server("D01 error with level 2 at the top => no laser", { 'error("no laser", 2)' })
server("D02 a helper that blames who called its caller => bad thing", { 'local function need(x) if not x then error("bad thing", 3) end end need(false)' })
edit("D03 error with level 2 in an edit part => kit's own line: no laser, and no other word of kit", 'error("no laser", 2)')
server("D04 table is now a thing of the map => 1, then 2", { "table = workspace return 1", "return 2" })
server("D05 type is now a text => Fire", { 'type = "Fire" return type' })
server("D06 string is now a text => abc", { 'string = "abc" return string' })
edit("D07 the same in an edit part => Fire", 'type = "Fire" table = 5 return type')
server("D08 os is now a text => windows, then 2", { 'os = "windows" return os', "return 2" })
server("D09 three dots in a server part => an answer", { "local first = ... return first" })
edit("D11 three dots in an edit part => 0", 'return select("#", ...)')
edit("G01 199 locals in an edit part => 199", `local {table.concat(names, ",")} = 1 a199 = 199 return a199`)
server("D05b next is now a thing, then a table => 1 | [2]", { "next = workspace return 1", "return { 2 }" })
server("D12 a chain of 30,000 tables => an answer", { "local t = {} for i = 1, 30000 do t = { next = t } end return t" })
server("D17 table.pack with nothing first => why", { 'return table.pack(nil, "why")' })
server("D18 a __tostring that gives a number => an answer", { "print(setmetatable({}, { __tostring = function() return 5 end }))" })
server("N04 a zero byte is not a backslash and a zero => two different texts", { 'return { "a\\0b", "a\\\\0b" }' })
server('A01 an empty text => not the same as nothing', { 'return ""', "return" })
edit("D20 5,000 numbers from edit into the game => a table there", "local t = {} for i = 1, 5000 do t[i] = i end return t", true)
edit("N03 a chain of 1,500 tables from edit into the game => a table there", "local t = {} for i = 1, 1500 do t = { next = t } end return t", true)
server("L2 a late print of part 1 => part 2 says only 2", { 'task.delay(0.1, function() print("late") end) return 1', "task.wait(0.3) return 2" })
server("L1 a caught error in a value and a print => his line 2, twice", { 'local _, e = pcall(function() error("boom") end) print(e) return e' })
edit("L4 a buffer and a function from edit => they are missing, and the answer says so", "return { a = 1, b = buffer.create(4), f = print }", true)
edit("L15 80,000 numbers => too big, an error for who asks", "local t = {} for i = 1, 19000 do t[i] = i / 7 end return t", true)

-- Whose screen a part runs on, and what a game without players waits for. These two say themselves whether they are right.
local function go(count, heard, part)
	local env = world(heard)
	local began = os.clock()
	local KIT = assert(env.loadstring(OURS, "ours"))()("Server", "KITab", { part }, false, 1, count, {})
	KIT.F[1] = function() return "Character" end
	KIT.go()
	return heard, os.clock() - began
end
local two = go(2, { players = { { Name = "Player1" }, { Name = "Player2" } } }, { n = 1, kind = "client", max = 3, seconds = 0, player = 2 })
print("\nplayer=2 => " .. tostring(two[2]))
local alone, seconds = go(0, { players = {}, spawns = true }, { n = 1, kind = "server", max = 3, seconds = 0, player = 1, stand = true })
print(string.format("players=0 and the word Character => %s, after %.1f s", tostring(alone[2]), seconds))
assert(two[2] == "KITab|1|good|1|1|played by Player2", "a part of player 2 ran at somebody else's")
assert(alone[2] == "KITab|1|good|1|1|Character" and seconds < 1, "waited for a character that never comes")
