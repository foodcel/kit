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
