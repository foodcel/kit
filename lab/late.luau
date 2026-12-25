--@ job a menu that comes late: every button gets its 3 s from when it is there
-- A click that waited 4 s for the menu had no patience left: it pressed beside a button that still slid in, and gave up at once under a curtain
-- that goes a second later. Any place will do: kit do x.rbxl < lab/late.luau
--@ client max=100s
local gui = game.Players.LocalPlayer:WaitForChild("PlayerGui")
task.wait(1)
for _, s in gui:GetChildren() do if s:IsA("ScreenGui") then s.Enabled = false end end -- an empty screen, as while a game loads
local lines, wrong = {}, 0
local function make(kind, name, parent, x, y, w, h, set)
	local o = Instance.new(kind) o.Name, o.Position, o.Size = name, UDim2.fromOffset(x, y), UDim2.fromOffset(w, h)
	for k, v in set or {} do o[k] = v end
	o.Parent = parent
	return o
end
-- `build` runs after `after` seconds and gives the button; `least` and `most`: how long the click may take; `fails`: it must be refused
local function try(name, after, least, most, fails, build)
	local screen, got = Instance.new("ScreenGui"), nil
	screen.Name, screen.DisplayOrder, screen.ResetOnSpawn = "Try", 20, false
	task.delay(after, function()
		screen.Parent = gui
		local b = build(screen)
		if b then b.MouseButton1Click:Connect(function() got = b.Name end) end
	end)
	local began = os.clock()
	local fine, said = pcall(KIT.INPUT.click, "words", "Drive", false, 12)
	local took = os.clock() - began
	local right = fine == not fails and (fails or got == "Drive") and took > least and took < most
	if not right then wrong += 1 end
	table.insert(lines, `{if right then "  " else "X "}{name}: {if fine then "OK" else "refused"} after {math.floor(took * 100) / 100} s, pressed {got}: {string.sub(tostring(said), 1, 150)}`)
	screen:Destroy()
	task.wait(0.2)
end
local TEXT = { Text = "Drive" }
try("slides in for 0.8 s", 4, 4.7, 6.5, false, function(s)
	local b = make("TextButton", "Drive", s, 20, 100, 60, 40, TEXT)
	game:GetService("TweenService"):Create(b, TweenInfo.new(0.8, Enum.EasingStyle.Linear), { Position = UDim2.fromOffset(900, 300) }):Play()
	return b
end)
try("under a curtain that goes after 1 s", 4, 4.9, 6.5, false, function(s)
	local b = make("TextButton", "Drive", s, 300, 200, 200, 50, TEXT)
	local c = make("Frame", "Curtain", s, 0, 0, 3000, 3000, { ZIndex = 9, Active = true })
	task.delay(1, function() c:Destroy() end)
	return b
end)
try("scrolled out of its list", 4, 4, 6.5, false, function(s)
	local list = make("ScrollingFrame", "List", s, 100, 100, 300, 200, { CanvasSize = UDim2.fromOffset(0, 1000) })
	return make("TextButton", "Drive", list, 0, 700, 200, 40, TEXT)
end)
try("another button first, ours 2.5 s later, sliding", 0, 3.2, 5, false, function(s)
	make("TextButton", "Other", s, 100, 400, 200, 50, { Text = "Other" })
	task.wait(2.5)
	local b = make("TextButton", "Drive", s, 20, 100, 60, 40, TEXT)
	game:GetService("TweenService"):Create(b, TweenInfo.new(0.8, Enum.EasingStyle.Linear), { Position = UDim2.fromOffset(900, 300) }):Play()
	return b
end)
try("under a lid that stays", 0, 2.9, 4, true, function(s)
	local b = make("TextButton", "Drive", s, 300, 200, 200, 50, TEXT)
	make("Frame", "Lid", s, 250, 150, 400, 200, { ZIndex = 9, Active = true })
	make("TextButton", "Other", s, 100, 400, 200, 50, { Text = "Other" }) -- else the screen counts as still loading
	return b
end)
try("never there, but another one is", 0, 2.9, 4, true, function(s) make("TextButton", "Other", s, 100, 400, 200, 50, { Text = "Other" }) return nil end)
for _, s in gui:GetChildren() do if s:IsA("ScreenGui") then s.Enabled = true end end
local all = `{#lines} late menus, {wrong} wrong\n` .. table.concat(lines, "\n")
assert(wrong == 0, all)
return all
