--@ job E01 a caught error, in a value and in a print, server => line 3 twice, 4, and a trace with line 5 and kit's own
--@ server
local _, e = pcall(function() error("boom") end) print(e)
local n = debug.info(1, "l")
return e, n, debug.traceback()

--@ job E02 the same in client and edit => line 9 and 11
--@ edit
return select(2, pcall(function() error("in edit") end))
--@ client
return select(2, pcall(function() error("in client") end))

--@ job E03 a late print of part 1 => part 2 shows only 2
--@ server
task.delay(0.3, function() print("late, of part 1") end) return 1
--@ server
task.wait(1) return 2

--@ job E04 R under another name => 41, 41
--@ edit
return 41
--@ server
local before = R return before[1]
--@ client
return table.unpack(R)

--@ job E05 what no attribute can hold => a word in part 1, then nil nil and 7
--@ edit
return { d = DateTime.now(), b = buffer.create(4), n = 7 }
--@ server
return R[1].d, R[1].b, R[1].n

--@ job E06 a bare game => the script's error is listed
--@ edit
local s = Instance.new("Script") s.Source = "error('broken at once')" s.Parent = game:GetService("ServerScriptService")
--@ game

--@ job E07 two players => BAD, not built yet
--@ game players=2
--@ server
return 1

--@ job E08 another screen => BAD, not built yet
--@ game size=844x390
--@ client
return 1

--@ job E09 an error of two lines => both lines
--@ edit
local s = Instance.new("Script") s.Source = "task.wait(0.5) error('Config is wrong:\\nthe price of Sword is missing')" s.Parent = game:GetService("ServerScriptService")
--@ wait 1s

--@ job E10 an empty text, and nothing => "" and no value
--@ server
return ""
--@ server
return

--@ job E11 5,000 numbers from edit => 5000 5000
--@ edit
local t = {} for i = 1, 5000 do t[i] = i end return t
--@ server
return #R[1], R[1][5000]

--@ job E12 too much from edit => 1, then a FAIL that says too big, on line 70
--@ edit
local t = {} for i = 1, 15000 do t[i] = i / 7 end return t
--@ server
print(1)
return #R[1]

--@ job E13 a click on nothing => FAIL without a line of kit
--@ click Buy the moon

--@ job E14 code on the line of its part => 5, then an error on line 77
--@ server return 5
--@ client try error("here")

--@ job E15 the player is thrown out => 0; then the next job is ready within 30 s
--@ server
game:GetService("Players"):ClearAllChildren() return #game:GetService("Players"):GetPlayers()

--@ job E16 the next one => 3
--@ server return 3
