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
		return o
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
try("a heading says it, a button says more", "Claim", "Daily Rewards", function(put) put("TextLabel", "Title", "Daily Rewards", 700) put("TextButton", "Claim", "Claim Daily Rewards", 1000) end)
try("the same, a wall over the heading", "Claim", "Daily Rewards", function(put) put("TextLabel", "Title", "Daily Rewards", 700) put("Frame", "Wall", nil, 700, { ZIndex = 5 }) put("TextButton", "Claim", "Claim Daily Rewards", 1000) end)
try("two dialogs, the upper one is free", "Upper", "OK", function(put)
	put("TextButton", "Lower", "OK", 700) put("Frame", "Dialog", nil, 700, { ZIndex = 5 })
	put("ImageButton", "Upper", nil, 1000, { ZIndex = 6 }) put("TextLabel", "Words", "OK", 1000, { ZIndex = 7, BackgroundTransparency = 1 })
end)
try("two dialogs, labels on their buttons", "Upper", "OK", function(put)
	put("ImageButton", "Lower", nil, 700) put("TextLabel", "Words1", "OK", 700, { ZIndex = 2, BackgroundTransparency = 1 }) put("Frame", "Dialog", nil, 700, { ZIndex = 5 })
	put("ImageButton", "Upper", nil, 1000, { ZIndex = 6 }) put("TextLabel", "Words2", "OK", 1000, { ZIndex = 7, BackgroundTransparency = 1 })
end)
try("a button and the shadow of its words", "Go", "Go", function(put) put("TextButton", "Go", "Go", 700) put("TextLabel", "Shadow", "Go", 700, { BackgroundTransparency = 1, ZIndex = 5 }) end)
try("the words inside an image button", "Buy", "Buy", function(put) put("TextLabel", "Words", "Buy", 0, { BackgroundTransparency = 1 }).Parent = put("ImageButton", "Buy", nil, 700) put("TextButton", "More", "Buy more", 1000) end)
try("the exact words beat the longer ones", "Short", "Buy", function(put) put("TextButton", "Long", "Buy 100", 700) put("TextButton", "Short", "Buy", 1000) end)
try("two buttons say the same", nil, "Buy", function(put) put("TextButton", "One", "Buy", 700) put("TextButton", "Two", "Buy", 1000) end)
try("words without a button", nil, "Level 5", function(put) put("TextLabel", "Words", "Level 5", 700) end)
try("a heading on a dialog over a button that closes it", "Claim", "Daily Rewards", function(put)
	put("ImageButton", "Dismiss", nil, 0, { Position = UDim2.new(), Size = UDim2.fromScale(1, 1), BackgroundTransparency = 1 }) put("Frame", "Dialog", nil, 600, { Size = UDim2.fromOffset(700, 60), ZIndex = 2 })
	put("TextLabel", "Title", "Daily Rewards", 700, { ZIndex = 3, BackgroundTransparency = 1 }) put("TextButton", "Claim", "Claim Daily Rewards", 1000, { ZIndex = 3 })
end)
try("the same, the dialog is a picture", "Claim", "Daily Rewards", function(put)
	put("ImageButton", "Dismiss", nil, 0, { Position = UDim2.new(), Size = UDim2.fromScale(1, 1), BackgroundTransparency = 1 })
	put("ImageLabel", "Dialog", nil, 600, { Size = UDim2.fromOffset(700, 60), ZIndex = 2, BackgroundTransparency = 1, Image = "rbxasset://textures/ui/GuiImagePlaceholder.png" })
	put("TextLabel", "Title", "Daily Rewards", 700, { ZIndex = 3, BackgroundTransparency = 1 }) put("TextButton", "Claim", "Claim Daily Rewards", 1000, { ZIndex = 3 })
end)
try("a word on a picture that has it as its name", "Buy", "Buy", function(put) put("ImageButton", "Buy", nil, 700) put("TextLabel", "Words", "Buy", 700, { ZIndex = 2, BackgroundTransparency = 1 }) end)
try("tap anywhere", "Start", "Tap to start", function(put) put("TextButton", "Start", "", 0, { Position = UDim2.new(), Size = UDim2.fromScale(1, 1), BackgroundTransparency = 1 }) put("TextLabel", "Words", "Tap to start", 700, { ZIndex = 2, BackgroundTransparency = 1 }) end)
try("a picture named Buy, and the word Buy on another button", nil, "Buy", function(put) put("ImageButton", "Buy", nil, 700) put("ImageButton", "Real", nil, 1000) put("TextLabel", "Words", "Buy", 1000, { ZIndex = 2, BackgroundTransparency = 1 }) end)
try("a picture named Close, and a button that says more", "Close", "Close", function(put) put("ImageButton", "Close", nil, 700) put("TextButton", "Other", "Close shop", 1000) end)
try("a heading scrolled out of a list, and a tab", "Tab", "Shop", function(put)
	local list = put("ScrollingFrame", "List", nil, 700, { Size = UDim2.fromOffset(200, 200), CanvasSize = UDim2.fromOffset(0, 900) })
	put("TextLabel", "Title", "Shop", 0, { Position = UDim2.fromOffset(0, 600) }).Parent = list
	put("TextButton", "Tab", "Shop", 1000)
end)
try("the exact pair under a wall", nil, "Play", function(put) put("ImageButton", "Lower", nil, 700) put("TextLabel", "Words", "Play", 700, { ZIndex = 2, BackgroundTransparency = 1 }) put("Frame", "Wall", nil, 700, { ZIndex = 5 }) put("TextButton", "Now", "Play now", 1000) end)
local function toggle(put)
	local b = put("ImageButton", "Toggle", nil, 700)
	put("TextLabel", "On", "Equip", 0, { Position = UDim2.new() }).Parent = b
	put("TextLabel", "Off", "Unequip", 0, { Position = UDim2.new(), Visible = false }).Parent = b
end
try("a hidden label in a button", nil, "Unequip", toggle)
try("the label that shows in it", "Toggle", "Equip", toggle)
try("a wall over Delete with a hidden Soon in it", nil, "Delete", function(put)
	put("TextLabel", "Soon", "Soon", 0, { Visible = false }).Parent = put("TextButton", "Delete", "Delete", 700)
	put("Frame", "Wall", nil, 700, { ZIndex = 5 }) put("TextButton", "All", "Delete all", 1000)
end)
try("a hidden frame with words in a button", nil, "Owned", function(put)
	local b = put("TextButton", "Card", "Sword", 700)
	local f = put("Frame", "Badge", nil, 0, { Visible = false }) f.Parent = b
	put("TextLabel", "Words", "Owned", 0).Parent = f
end)
local function shop(put, faded)
	local s = put("CanvasGroup", "Shop", nil, 600, { Size = UDim2.fromOffset(300, 200), BackgroundTransparency = 1, GroupTransparency = faded })
	put("TextButton", "Buy", "Buy", 0, { Position = UDim2.fromOffset(20, 20) }).Parent = s
	return s
end
try("a shop that has faded away", nil, "Buy", function(put) shop(put, 1) end)
try("a shop that fades in", "Buy", "Buy", function(put)
	local s = shop(put, 1)
	task.delay(0.5, function() for i = 9, 0, -1 do s.GroupTransparency = i / 10 task.wait(0.05) end end)
end)
try("a label that has faded away in a button", nil, "Unequip", function(put)
	local b = put("ImageButton", "Toggle", nil, 700)
	put("TextLabel", "On", "Equip", 0, { Position = UDim2.new(), BackgroundTransparency = 1 }).Parent = b
	put("TextLabel", "Off", "Unequip", 0, { Position = UDim2.new(), BackgroundTransparency = 1, TextTransparency = 1 }).Parent = b
end)
try("a heading on a dialog with a gradient", "Claim", "Daily Rewards", function(put)
	put("ImageButton", "Dismiss", nil, 0, { Position = UDim2.new(), Size = UDim2.fromScale(1, 1), BackgroundTransparency = 1 })
	Instance.new("UIGradient", put("Frame", "Dialog", nil, 600, { Size = UDim2.fromOffset(700, 60), ZIndex = 2 })).Transparency = NumberSequence.new({ NumberSequenceKeypoint.new(0, 1), NumberSequenceKeypoint.new(0.5, 0), NumberSequenceKeypoint.new(1, 1) })
	put("TextLabel", "Title", "Daily Rewards", 700, { ZIndex = 3, BackgroundTransparency = 1 }) put("TextButton", "Claim", "Claim Daily Rewards", 1000, { ZIndex = 3 })
end)
try("words in a picture", "PlaySinglePlayer", "PLAY SINGLE PLAYER", function(put) put("ImageButton", "PlayCoop", nil, 700) put("ImageButton", "PlaySinglePlayer", nil, 1000) end)
try("words in a picture, and a button that says them", "Real", "Play Coop", function(put) put("ImageButton", "PlayCoop", nil, 700) put("TextButton", "Real", "Play coop", 1000) end)
try("a sign is no other sign", nil, "+", function(put) put("ImageButton", "-", nil, 700) put("ImageButton", "_", nil, 1000) end)
local all = `{#lines} screens, {wrong} wrong\n` .. table.concat(lines, "\n")
assert(wrong == 0, all)
return all
