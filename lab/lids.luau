--@ job kit and a real click agree about every lid
-- Does kit say "covers it" exactly when a click ends there (F333)? Any place will do: kit do x.rbxl < lab/lids.luau
--@ client max=100s
local gui = game.Players.LocalPlayer:WaitForChild("PlayerGui")
local UIS, LEFT, n = game:GetService("UserInputService"), Enum.UserInputType.MouseButton1, 0
local below = Instance.new("ScreenGui") below.Name, below.DisplayOrder, below.ResetOnSpawn, below.Parent = "Below", 0, false, gui
local button = Instance.new("TextButton") button.Name, button.Position, button.Size, button.Parent = "Go", UDim2.fromOffset(700, 100), UDim2.fromOffset(120, 60), below
button.MouseButton1Click:Connect(function() n += 1 end)
task.wait(1.5)
local at, hand = button.AbsolutePosition + button.AbsoluteSize / 2 + game:GetService("GuiService"):GetGuiInset(), UIS:CreateVirtualInput()
local function click()
	n = 0
	hand:SendMousePosition(at) task.wait(0.03)
	hand:SendMouseButton(at, LEFT, true) task.wait(0.03)
	hand:SendMouseButton(at, LEFT, false) task.wait(0.1)
	return n == 1
end
click()
assert(click(), "the button works without a lid")
local lines, wrong, looks = {}, 0, 0
for _, kind in { "Frame", "ScrollingFrame", "TextLabel", "ImageLabel", "CanvasGroup", "ViewportFrame", "TextButton", "ImageButton", "TextBox" } do
	for _, active in { true, false } do
		for _, how in { "glass", "solid", "itself not Interactable", "its frame not Interactable", "that frame above a folder", "scrolling off", "in a group that has faded" } do
			if how == "scrolling off" and kind ~= "ScrollingFrame" then continue end
			local above = Instance.new("ScreenGui") above.Name, above.DisplayOrder, above.ResetOnSpawn = "Above", 10, false
			local mid = Instance.new("Frame") mid.Name, mid.Size, mid.BackgroundTransparency, mid.Parent = "Mid", UDim2.fromScale(1, 1), 1, above
			local lid = Instance.new(kind) lid.Name, lid.Size, lid.Active, lid.BackgroundTransparency = "Lid", UDim2.fromScale(1, 1), active, if how == "solid" then 0 else 1
			if lid:IsA("TextLabel") or lid:IsA("TextButton") or lid:IsA("TextBox") then lid.Text = "" end
			if how == "itself not Interactable" then lid.Interactable = false elseif string.find(how, "frame") then mid.Interactable = false elseif how == "scrolling off" then lid.ScrollingEnabled = false end
			if how == "that frame above a folder" then
				mid = Instance.new("Folder", mid)
			end
			if how == "in a group that has faded" then
				mid = Instance.new("CanvasGroup", mid) mid.Size, mid.BackgroundTransparency, mid.GroupTransparency, lid.BackgroundTransparency = UDim2.fromScale(1, 1), 1, 1, 0
			end
			lid.Parent = mid above.Parent = gui
			task.wait(0.05)
			local fine = KIT.INPUT.onscreen(button)
			local passes = click()
			local right = if how == "solid" then not fine else fine == passes
			looks += 1
			if not right then wrong += 1 end
			table.insert(lines, `{if right then "  " else "X "}{kind} {if active then "Active" else "not Active"}, {how}: the click {if passes then "passes" else "ends there"}, kit {if fine then "sees it" else "covered"}`)
			above:Destroy()
		end
	end
end
local all = `{looks} lids, kit and the click disagree at {wrong}\n` .. table.concat(lines, "\n")
assert(wrong == 0, all)
return all
