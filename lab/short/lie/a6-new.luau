--@ job N01 the server alone => 0
--@ game players=0
--@ server
task.wait(1) return #game:GetService("Players"):GetPlayers()

--@ job N02 a userdata of the client's own => a FAIL or null that says what can not travel; 2
--@ client try
return { x = 1, p = newproxy() }
--@ server
return R[1] and R[1].x, 2

--@ job N03 a chain of 1,500 tables from edit to the game => 1500, or a word that it was cut
--@ edit
local t = {} for i = 1, 1500 do t = { next = t } end return t
--@ server max=5s
local n, t = 0, R[1] while type(t) == "table" and t.next do n += 1 t = t.next end return n

--@ job N04 a zero byte is not a backslash and a zero => two different texts
--@ server
return { "a\0b", "a\\0b" }

--@ job N05 a long print before an error => FAIL: line 25: the real reason
--@ server
print(string.rep("é", 40000))
error("the real reason")

--@ job N06 a function inside a value, both sides => 5 and a word that a function can not travel | nil
--@ server
return { x = 5, f = function() return 1 end }
--@ client
return R[1].x, R[1].f
