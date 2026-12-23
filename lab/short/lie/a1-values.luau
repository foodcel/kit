--@ job A01 texts and numbers => every one exactly as written; an empty text can be told from nothing, nil from "null"
--@ server
return "  before and after  ", " ", "%0A%", "a|b|1|2|c"
--@ server
return ""
--@ server
return "null"
--@ server
return nil
--@ server
return 0/0, 1/0, -1/0, -0, 2^53, 0.1 + 0.2, 1e100, 123456789.125
--@ server
return "a\r\nb\tc\27[31m"
--@ server
return "C:\\Users\\Someone\\x https://a.b/?ticket=abc&password=1234 10.2.3.4 someone@example.com"
--@ client
return "C:\\Users\\Someone\\x https://a.b/?ticket=abc&password=1234 10.2.3.4 someone@example.com"

--@ job A02 spaces where our pieces are cut => 799 a, 2 spaces, 790 b, 5 spaces, one bar
--@ server
return string.rep("a", 799) .. "  " .. string.rep("b", 790) .. "     |"

--@ job A03 tables with strange metatables => {"a":1} | {"a":1} | {} or the text hello | keys in the game's words | both "1" keys | <itself> | kinds, no crash
--@ server
return setmetatable({ a = 1 }, { __index = function() error("index") end, __len = function() error("len") end, __metatable = "locked" })
--@ client
return setmetatable({ a = 1 }, { __index = function() task.wait(9) end, __iter = function() error("iter") end, __call = function() error("call") end })
--@ server
return setmetatable({}, { __tostring = function() return "hello" end })
--@ server
return { [workspace] = 1, [true] = 2, [Vector3.one] = 3 }
--@ server
return { ["1"] = "text", [1] = "number", x = 1 }
--@ server
local t = { n = 1 } t.me = t t.list = { t } return t
--@ server
return typeof(print), buffer.create(2) ~= nil, Color3.new(1, 0, 0), Enum.Material.Wood, CFrame.new(1, 2, 3), DateTime.fromUnixTimestamp(0)

--@ job A04 errors that are no plain text => the reason is what was thrown: nil | {"code":1} | both lines | no line | assertion failed! | m | shop is closed | 42
--@ server try
error(nil)
--@ server try
error({ code = 1 })
--@ server try
error("first\nsecond")
--@ server try
error("no place", 0)
--@ server try
assert(false)
--@ server try
assert(nil, "m")
--@ server try
error(setmetatable({ code = 7 }, { __tostring = function() return "shop is closed" end }))
--@ client try
error(setmetatable({ code = 7 }, { __tostring = function() return "shop is closed" end }))
--@ server try
error(42)

--@ job A05 a caught error inside a value => the line is the agent's own: 61 | 64 | 66 | 69 | 72, never a name of kit
--@ server
local _, e = pcall(function() error("boom") end) return e
--@ client

local _, e = pcall(function() error("boom") end) return e
--@ server
local _, e = pcall(function() error("boom") end) print(e)

--@ server
return debug.info(1, "l")

--@ server
return debug.traceback("here")

--@ job A06 an edit part with a caught error inside => line 77, never a name of kit
--@ edit

local _, e = pcall(function() error("boom") end) return e

--@ job A07 a late print => part 2 says 2, part 4 says 4 and nothing of the part before
--@ server
task.delay(0.3, function() print("late, of part 1") end) return 1
--@ server
task.wait(1) return 2
--@ client
task.delay(0.3, function() print("late, of part 3") end) return 3
--@ client
task.wait(1) return 4

--@ job A08 R under another name => 41 | 41 | 41
--@ edit
return 41
--@ server
local before = R return before[1]
--@ server
return table.unpack(R)
--@ client
for n, v in R do return v end

--@ job A09 all kinds from edit to the game => every name with its kind, none is nil
--@ edit
return { d = DateTime.now(), e = Enum.Material.Wood, v = Vector3.one, c = CFrame.new(1, 2, 3), tw = TweenInfo.new(1), n = NumberRange.new(1, 2), b = buffer.create(4), ray = Ray.new(Vector3.zero, Vector3.one), f = Font.fromEnum(Enum.Font.Arial), u = UDim2.new(), s = NumberSequence.new(1), col = BrickColor.new("Really red"), pp = PhysicalProperties.new(1, 1, 1), v2 = Vector2int16.new(1, 2), nul = "a\0b", bin = "\255\254" }
--@ server
local out = {} for _, k in string.split("d e v c tw n b ray f u s col pp v2 nul bin", " ") do table.insert(out, k .. "=" .. typeof(R[1][k])) end return table.concat(out, " ")
--@ client
local out = {} for _, k in string.split("d e v c tw n b ray f u s col pp v2 nul bin", " ") do table.insert(out, k .. "=" .. typeof(R[1][k])) end return table.concat(out, " ")

--@ job A10 300 parts from edit to both sides => 300 300 | 300 300
--@ edit
local all = {} for i = 1, 300 do local p = Instance.new("Part") p.Anchored = true p.Name = "P" .. i p.Parent = workspace all[i] = p end return all
--@ client
local n = 0 for _, p in R[1] do n += p:IsDescendantOf(workspace) and 1 or 0 end return #R[1], n
--@ server
local n = 0 for _, p in R[1] do n += p:IsDescendantOf(workspace) and 1 or 0 end return #R[1], n

--@ job A11 R holds itself, a frozen one, a class => no crash; 3 | 7
--@ server
return R
--@ server
return table.freeze({ 1, 2, 3 })
--@ client
return R[2][3]
--@ server
local C = {} C.__index = C function C:get() return self.x end return setmetatable({ x = 7 }, C)
--@ server
return R[4]:get()
