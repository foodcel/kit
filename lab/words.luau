--@ job words go to the button that says them, or to none
-- `click "Delete"` must not press "Delete all" because something lies over "Delete" (F334). Any place will do: kit do x.rbxl < lab/words.luau
--@ client max=100s
local gui = game.Players.LocalPlayer:WaitForChild("PlayerGui")
task.wait(1)
local lines, wrong = {}, 0
local function try(name, want, words, build)
	local screen, got = Instance.new("ScreenGui"), nil
	screen.Name, screen.DisplayOrder, screen.ResetOnSpawn = "Try", 20, false
	local function put(kind, called, text, x, set)
		local o = Instance.new(kind) o.Name, o.Position, o.Size = called, UDim2.fromOffset(x, 100), UDim2.fromOffset(150, 60)
		if text then o.Text = text end
		for k, v in set or {} do o[k] = v end
		o.Parent = screen
		if o:IsA("GuiButton") then o.MouseButton1Click:Connect(function() got = called end) end
	end
	build(put) screen.Parent = gui
	task.wait(0.1)
	local fine, said = pcall(KIT.INPUT.click, "words", words, false, 3)
	local right = got == want and fine == (want ~= nil)
	if not right then wrong += 1 end
	table.insert(lines, `{if right then "  " else "X "}{name}: pressed {got}, wanted {want}, {if fine then "OK" else "refused"}: {said}`)
	screen:Destroy()
	task.wait(0.1)
end
local CLEAR, OFF = { BackgroundTransparency = 1, ZIndex = 5 }, { BackgroundTransparency = 1, ZIndex = 5, Active = false }
try("label under a clear hit box", nil, "Delete", function(put) put("TextLabel", "Words", "Delete", 700) put("ImageButton", "Hit", nil, 700, CLEAR) put("TextButton", "All", "Delete all", 1000) end)
try("the same, hit box not Active", nil, "Delete", function(put) put("TextLabel", "Words", "Delete", 700) put("ImageButton", "Hit", nil, 700, OFF) put("TextButton", "All", "Delete all", 1000) end)
try("the looser one comes first", nil, "Delete", function(put) put("TextButton", "All", "Delete all", 1000) put("TextLabel", "Words", "Delete", 700) put("ImageButton", "Hit", nil, 700, CLEAR) end)
try("a free button says the same", "Free", "Delete", function(put) put("TextLabel", "Words", "Delete", 700) put("ImageButton", "Hit", nil, 700, CLEAR) put("TextButton", "Free", "Delete", 1000) end)
try("the exact one is hidden", "Now", "Play", function(put) put("TextButton", "Play1", "Play", 700, { Visible = false }) put("TextButton", "Now", "Play now", 1000) end)
try("the exact one is parked beside the screen", "Now", "Play", function(put) put("TextButton", "Play1", "Play", -700) put("TextButton", "Now", "Play now", 1000) end)
try("the exact one lies under a wall", nil, "Play", function(put) put("TextButton", "Play1", "Play", 700) put("Frame", "Wall", nil, 700, { ZIndex = 5 }) put("TextButton", "Now", "Play now", 1000) end)
try("a dot on its middle", nil, "Delete", function(put) put("TextLabel", "Words", "Delete", 700) put("ImageButton", "Hit", nil, 700, CLEAR) put("Frame", "Dot", nil, 772, { ZIndex = 6, Size = UDim2.fromOffset(6, 60) }) put("TextButton", "All", "Delete all", 1000) end)
try("label over its button", "Under", "Go", function(put) put("TextButton", "Under", "", 700) put("TextLabel", "Words", "Go", 700, CLEAR) end)
local all = `{#lines} screens, {wrong} wrong\n` .. table.concat(lines, "\n")
assert(wrong == 0, all)
return all
