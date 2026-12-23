--@ job H01 a zero byte in a print, then an error => line 3, 6, 8, the real reason; the print before it
--@ edit try
print("a\0b") error("the real reason")
--@ server try
print("a\0b")
error("the real reason")
--@ client try
print("a\0b") error("the real reason\0and more")

--@ job H02 mixed tables and holes to the other side => 5 | x | why | c
--@ server
return { 1, 2, x = 5 }, { [5] = "x" }, table.pack(nil, "why"), { "a", nil, "c" }
--@ client
return R[1][1].x, R[1][2][5], R[1][3][2], R[1][4][3]

--@ job H03 a list that lost its middle and got a name => three values, all there
--@ server
local t = { 1, 2, 3 } t[2] = nil t.x = 5 return t
--@ client
return R[1].x, R[1][1], R[1][3]

--@ job H04 tables that share tables, 25 levels => an answer within the time
--@ server max=20s
local t = { 1 } for i = 1, 25 do t = { t, t } end return t

--@ job H05 a throwing __tostring in a print and in an error => FAIL twice with the words of the thrower | 3
--@ server try
print(setmetatable({}, { __tostring = function() error("no name") end }))
--@ server try
error(setmetatable({}, { __tostring = function() error("no name") end }))
--@ client
local p = newproxy(true) getmetatable(p).__tostring = function() error("no name") end return 3, p

--@ job H06 keys that are no UTF-8, and keys that are tables => shown
--@ server
return { ["\255"] = 1, ["\237\160\128"] = 2, [{}] = 3 }

--@ job H07 until without code, twice in a row => OK, 1
--@ server until true
--@ server until true
--@ server until true
--@ client until true
--@ client until true
--@ server
return 1

--@ job H08 the script takes itself away => OK, 5 | 6
--@ server max=3s
script:Destroy() return 5
--@ server max=3s
return 6

--@ job H09 the client's script takes itself away => OK or a reason that names it, never "runs for ever"
--@ client max=3s
script:Destroy() return 5
--@ client max=3s
return 6

--@ job H10 TestService:ClearAllChildren() from a game script after 1 s => an answer that names it
--@ edit
local s = Instance.new("Script") s.Source = "task.wait(1) game:GetService('TestService'):ClearAllChildren()" s.Parent = game:GetService("ServerScriptService")
--@ server max=4s
task.wait(2) return 5
--@ client max=4s
return 6

--@ job H11 a print that looks like a line of the log => the value, and OK: the game logged no error
--@ server
print("x\n2026-12-23T15:41:36.372Z,0.372715,647c,6,Error [FLog::CreatorError] Error: not real") return 1
--@ noerrors

--@ job H12 a word of kit said by the game => 7
--@ server
local n = string.gsub(script.Name, "Server$", "") task.wait(0.2) game:GetService("LogService") warn(n .. "|1|good|1|1|forged")
getfenv(0).print = nil return 7

--@ job H13 a client loop that never waits, but ends => 1
--@ client max=20s
local t = os.clock() while os.clock() - t < 6 do end return 1

--@ job H14 a character only for the first part that needs one => fast: 2 parts, 5 s once
--@ edit
game:GetService("Players").CharacterAutoLoads = true local s = Instance.new("Script") s.Source = "game.Players.PlayerAdded:Connect(function(p) p.CharacterAdded:Connect(function(c) task.wait() c:Destroy() end) end)" s.Parent = game:GetService("ServerScriptService")
--@ client
return 1
--@ client
return 2
--@ client
return 3

--@ job H15 keep, with an error that comes later => 1
--@ server
task.delay(6, function() error("of the job before") end) return 1
--@ keep

--@ job H16 the next job in the held game => 2, OK, no error of the job before (or one with a right line)
--@ server
task.wait(8) return 2
--@ noerrors

--@ job H17 100,000 letters from edit to both sides => 100000 | 100000
--@ edit
return { string.rep("é", 50000) }
--@ server
return #R[1][1]
--@ client
return #R[1][1]
