-- The clock of src/input.luau without Studio, in 0.1 s: lune run lab/clock.luau
-- Red when a wait ends before its time on the wall, when slow frames make it longer, when a freeze eats it up, or when it goes on for more than a
-- minute because of freezes. And when a key is let go (`pass`) before the game has moved on so long, or later than twice its time (F362).
local fs, luau = require("@lune/fs"), require("@lune/luau")
local text = fs.readFile("src/input.luau")
local from = string.find(text, "local passed, stood", 1, true)
local to = select(2, string.find(text, "\nend\n", string.find(text, "local function pass", 1, true), true))
assert(from and to, "the clock is not where it was")
-- how long a wait of so many seconds takes on the wall when the frames take what `frame(n)` says, how often it says `alive`, and how far the game
-- has come: a frame moves it by 1/15 s at most (F351)
local function wall(seconds, frame, key)
	local now, n, said, game = 100, 0, 0, 7
	local function step(s)
		local took = math.max(frame(n + 1), s or 0)
		n, now, game = n + 1, now + took, game + math.min(took, 1 / 15)
	end
	local env = { math = math, os = { clock = function() return now end }, time = function() return game end, task = { wait = step }, says = function(how) if how == "" then said += 1 end end }
	local code, one = string.gsub(string.sub(text, from, to), "time%(%), nil", "time(), says")
	assert(one == 1, "`alive` is not where it was")
	local wait_for, pass = luau.load(luau.compile(code .. "\nreturn wait_for, pass"), { environment = env })()
	if key then pass(seconds) else wait_for(seconds, function() end, 0) end
	return now - 100, n, said, game - 7
end
for _, c in {
	{ "60 frames a second", 5, function() return 1 / 60 end, 5, 5.1 },
	{ "a key, its first frame 0.6 s", 0.5, function(n) return if n == 1 then 0.6 else 1 / 60 end, 0.59, 0.61 },
	{ "one frame of 0.6 s", 3, function(n) return if n == 9 then 0.6 else 1 / 60 end, 3, 3.02 },
	{ "one of 1.3 s", 2, function(n) return if n == 9 then 1.3 else 1 / 60 end, 1.99, 2.02 },
	{ "one freeze of 15 s", 15, function(n) return if n == 1 then 15 else 1 / 60 end, 29.7, 29.9 },
	{ "3 frames a second, 10 minutes", 600, function() return 0.3 end, 599.9, 600.4 },
	{ "2 frames a second, 5 s", 5, function() return 0.5 end, 5, 5.1 },
	{ "6 s in each frame", 3, function() return 6 end, 63, 69 },
} do
	local took, frames, said = wall(c[2], c[3])
	print(string.format("%-32s asked %5.1f s, took %6.1f s, %5d frames, said alive %d times", c[1], c[2], took, frames, said))
	assert(took >= c[4] and took <= c[5], c[1])
end
for _, c in {
	{ "W, 60 frames a second", 1, function() return 1 / 60 end, 1, 1.04, 1 },
	{ "W, its first frame 0.44 s", 1, function(n) return if n == 1 then 0.44 else 1 / 60 end, 1.36, 1.41, 1 },
	{ "W, 10 frames a second", 1, function() return 0.1 end, 1.5, 1.61, 1 },
	{ "W, 3 frames a second", 1, function() return 0.3 end, 2, 2.5, 0.4 },
	{ "a wait of one frame", 0.001, function() return 1 / 60 end, 0.01, 0.04, 0.001 },
} do
	local took, _, _, moved = wall(c[2], c[3], true)
	print(string.format("%-32s asked %5.3f s, took %5.2f s, the game moved by %4.2f", c[1], c[2], took, moved))
	assert(took >= c[4] and took <= c[5] and moved >= c[6], c[1])
end
print("ALL RIGHT")
