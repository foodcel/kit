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
