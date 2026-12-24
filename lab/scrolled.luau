--@ job a list item that is scrolled out, over all kinds of things
-- Its middle lies outside the list, often on the panel of the list: kit must scroll, not say "Panel covers it" (F335). Any place will do.
--@ client max=100s
local gui = game.Players.LocalPlayer:WaitForChild("PlayerGui")
task.wait(1)
local lines, wrong = {}, 0
local function make(kind, name, parent, x, y, w, h, set)
	local o = Instance.new(kind) o.Name, o.Position, o.Size = name, UDim2.fromOffset(x, y), UDim2.fromOffset(w, h)
	for k, v in set or {} do o[k] = v end
	o.Parent = parent
	return o
end
local function try(name, item, build)
	local screen, got = Instance.new("ScreenGui"), nil
	screen.Name, screen.DisplayOrder, screen.ResetOnSpawn = "Try", 20, false
	local panel, x, y = build(screen)
	local list = make("ScrollingFrame", "List", panel, x, y, 300, 200, { CanvasSize = UDim2.fromOffset(0, 1000) })
	for i = 1, 20 do
		local b = make("TextButton", "Item" .. i, list, 0, (i - 1) * 50, 200, 40, { Text = "Item " .. i })
		b.MouseButton1Click:Connect(function() got = i end)
	end
	screen.Parent = gui
	task.wait(0.1)
	local fine, said = pcall(KIT.INPUT.click, "words", "Item " .. item, false, 3)
	local right = fine and got == item
	if not right then wrong += 1 end
	table.insert(lines, `{if right then "  " else "X "}{name}: wanted {item}, pressed {got}, {if fine then "OK" else "refused"}: {said}`)
	screen:Destroy()
	task.wait(0.1)
end
try("over its own solid panel", 6, function(s) return make("Frame", "Panel", s, 400, 100, 600, 600), 20, 20 end)
try("over its own clear panel", 6, function(s) return make("Frame", "Panel", s, 400, 100, 600, 600, { BackgroundTransparency = 1 }), 20, 20 end)
try("under a footer of the panel", 6, function(s) local p = make("Frame", "Panel", s, 400, 100, 600, 600) make("Frame", "Footer", p, 0, 230, 600, 100, { ZIndex = 5 }) return p, 20, 20 end)
try("over another button outside", 6, function(s) local p = make("Frame", "Panel", s, 400, 100, 600, 600) make("TextButton", "Close", p, 20, 230, 300, 100, { Text = "Close", ZIndex = 5 }) return p, 20, 20 end)
try("off the screen", 19, function(s) return make("Frame", "Panel", s, 400, 100, 600, 600), 20, 20 end)
try("in view from the start", 2, function(s) return make("Frame", "Panel", s, 400, 100, 600, 600), 20, 20 end)
try("the list in a frame that cuts", 6, function(s) local p = make("Frame", "Panel", s, 400, 100, 600, 600) return make("Frame", "Cut", p, 0, 0, 500, 240, { ClipsDescendants = true }), 20, 20 end)
local all = `{#lines} lists, {wrong} wrong\n` .. table.concat(lines, "\n")
assert(wrong == 0, all)
return all
