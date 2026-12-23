--@ job D01 error with level 2 at the top of a server part => FAIL: no laser
--@ server
error("no laser", 2)

--@ job D02 a helper that blames who called its caller => FAIL: bad thing
--@ server
local function need(x) if not x then error("bad thing", 3) end end
need(false)

--@ job D03 error with level 2 in an edit part => FAIL: no laser
--@ edit
error("no laser", 2)

--@ job D04 a forgotten `local`: table is now a thing of the map => 1
--@ server
table = workspace return 1

--@ job D05 a forgotten `local`: type is now a text => Fire
--@ server
type = "Fire" return type

--@ job D06 a forgotten `local` in a client part: string is now a text => abc | 2
--@ client
string = "abc" return string
--@ server
return 2

--@ job D07 a forgotten `local` in an edit part: type and table => Fire
--@ edit
type = "Fire" table = 5 return type

--@ job D08 a forgotten `local`: os and task => windows
--@ server max=2s
os = "windows" task = "build it" return os

--@ job D09 three dots in a server part, legal in the spelling check => FAIL or null, but an answer
--@ server max=2s
local first = ... return first

--@ job D10 three dots in a client part => FAIL or null, but not "runs for ever"
--@ client max=2s
local first = ... return first

--@ job D11 three dots in an edit part => 0, a chunk gets nothing
--@ edit
return select("#", ...)

--@ job D12 a list of 30,000 links => FAIL or a cut value, but an answer
--@ server
local t = {} for i = 1, 30000 do t = { next = t } end return t

--@ job D13 a service nobody may read => FAIL with Roblox's reason, or its name
--@ server
return game:GetService("CoreGui")

--@ job D14 all services of the game => a list
--@ client
return #game:GetChildren(), game:GetChildren()

--@ job D15 bytes that only look like UTF-8 (half a sign of two) => the bytes, in edit
--@ edit
return "a\237\160\128b"

--@ job D16 the same in a table on the server => the bytes
--@ server
return { "a\237\160\128b" }

--@ job D17 table.pack with nothing first => the text why is there
--@ server
return table.pack(nil, "why")

--@ job D18 a print that Luau itself refuses: __tostring gives a number => FAIL: '__tostring' must return a string
--@ server
print(setmetatable({}, { __tostring = function() return 5 end }))

--@ job D19 an edit part that empties _G, then a save, then the game => 5 | 5, and a saved file
--@ edit
table.clear(_G) return 5
--@ server
return R[1]
--@ save C:/tmp/kit-new/lie/out19.rbxl

--@ job D20 5,000 short values from edit to the game => 5000
--@ edit
local t = {} for i = 1, 5000 do t[i] = i end return t
--@ server
return #R[1]
