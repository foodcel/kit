-- What a player does: finds a button by its words, brings it into view, clicks, points, types, holds a key; and what he sees.
-- It stands in front of play.luau and runs on the player's side, inside a part like any other. `input.rs` writes the calls.
-- The one idea: Studio gives a script of the game a mouse and a keyboard of its own (`CreateVirtualInput`). So nothing comes from
-- outside, no trip of 80 ms and no tool of 570, and the part's answer reaches the server behind everything the click has sent there.
local Run, UIS = game:GetService("RunService"), game:GetService("UserInputService")
local ME = game:GetService("Players").LocalPlayer -- nil on the server
local INPUT = {}
local CUT = "its middle is off the screen, or cut off by the frame around it"
local LEFT = Enum.UserInputType.MouseButton1

local function fail(why) error(why, 0) end

-- `PlayerGui.Shop.Buy`, as a job writes it: without the player's name, which is the owner's.
local function named(x)
	if ME.Character and x:IsDescendantOf(ME.Character) then return "the player's own " .. x.Name end
	return (string.gsub(x:GetFullName(), "^Players%.[^.]*%.", ""))
end

local function wait_for(seconds, f)
	local began = os.clock()
	while not f() and os.clock() - began < seconds do task.wait() end
	return f()
end

------------------------------------------------------------------------------------------------------------------- what he sees

-- What hides this point of the screen from him, looking at x if there is one. A thing that is only a picture may be a frame or a shine.
local function lid(at, x)
	for _, o in ME.PlayerGui:GetGuiObjectsAtPosition(at.X, at.Y) do
		if x and (o == x or o:IsDescendantOf(x)) then return nil end
		if o.BackgroundTransparency < 0.5 or o.Active then return `{named(o)} covers it` end
	end
	return x and CUT
end

-- Why he does not see the middle of x, or nil; and where on the screen it is, counted from the corner of the glass.
local function unseen(x)
	local inset = game:GetService("GuiService"):GetGuiInset()
	if x:IsA("GuiObject") then
		local o = x
		while o and o ~= game do
			if o:IsA("GuiObject") and not o.Visible then return `{named(o)}.Visible is false` end
			if o:IsA("LayerCollector") and not o.Enabled then return `{named(o)}.Enabled is false` end
			o = o.Parent
		end
		local at = x.AbsolutePosition + x.AbsoluteSize / 2
		return lid(at, x), at + inset
	end
	local eye, middle = workspace.CurrentCamera, if x:IsA("Model") then x:GetBoundingBox().Position else x.Position
	local p, inside = eye:WorldToViewportPoint(middle)
	local at = Vector2.new(p.X, p.Y)
	if not inside then return if p.Z < 0 then "it is behind the camera" else "it is outside the picture", at end
	local rule, through = RaycastParams.new(), {}
	for _ = 1, 50 do -- through glass, but not through a wall
		rule.FilterDescendantsInstances = through
		local hit = workspace:Raycast(eye.CFrame.Position, middle - eye.CFrame.Position, rule)
		local o = hit and hit.Instance
		if not o or o == x or o:IsDescendantOf(x) then break end
		if math.max(o.Transparency, o.LocalTransparencyModifier) < 0.5 then return `{named(o)} is in front of it`, at end
		table.insert(through, o)
	end
	return lid(at - inset), at
end

-- For the agent's own code: true, or false and why. So `assert(onscreen(x))` says it, too.
function INPUT.onscreen(x)
	if not ME then error("onscreen(x) stands in a client part: only the player has a screen", 2) end
	if typeof(x) ~= "Instance" or not (x:IsA("GuiObject") or x:IsA("Model") or x:IsA("BasePart")) then
		error(`onscreen(x) takes a gui object, a part or a model, not {if typeof(x) == "Instance" then x.ClassName else tostring(x)}`, 2)
	end
	local why = unseen(x)
	return why == nil, why and `{named(x)}: {why}`
end

-- Frame times until the function it gives back is called: 60 a second is the most our Studio makes (F272).
function INPUT.frames()
	local all, began = {}, os.clock()
	local hook = Run[if ME then "PreRender" else "Heartbeat"]:Connect(function(dt) table.insert(all, dt * 1000) end)
	return function()
		Run.Heartbeat:Wait() -- code without a pause holds up a frame that ends only now
		hook:Disconnect()
		table.sort(all)
		local function at(share) return string.format("%.1f ms", all[math.max(1, math.ceil(#all * share))]) end
		return `{#all} frames of the {if ME then "player" else "server"} in {string.format("%.1f", os.clock() - began)} s: middle {at(0.5)}, 99 of 100 within {at(0.99)}, slowest {at(1)}`
	end
end

------------------------------------------------------------------------------------------------------------------- what he means

local function plain(s) return string.lower(string.match((string.gsub(s, "%s+", " ")), "^ ?(.-) ?$")) end

local function own(o)
	if o:IsA("TextBox") and o.Text == "" then return o.PlaceholderText end
	return if o:IsA("TextLabel") or o:IsA("TextButton") or o:IsA("TextBox") then o.ContentText else ""
end

-- All words he can read now; and what each stands on.
local function read(from, out)
	for _, o in from:GetChildren() do
		if o:IsA("GuiObject") and not o.Visible or o:IsA("LayerCollector") and not o.Enabled then continue end
		if string.find(own(o), "%S") then out[own(o)] = true end
		read(o, out)
	end
	return out
end

-- Up to eight of these words, those first that share the most pairs of letters with what was wanted.
local function some(set, want)
	local all, like = {}, {}
	for s in set do
		table.insert(all, s)
		like[s] = 0
		for i = 1, #want - 1 do
			if string.find(string.lower(s), string.sub(want, i, i + 1), 1, true) then like[s] += 1 end
		end
	end
	table.sort(all, function(a, b) return if like[a] == like[b] then a < b else like[a] > like[b] end)
	return if #all == 0 then "nothing" else `"{table.concat(all, '", "', 1, math.min(8, #all))}"`
end

-- The button with these words, else nil and what is wrong. A label counts when a button lies under it: many games build them so.
local function by_words(text)
	local want, best, hits, there, wrong = plain(text), 0, {}, {}, nil
	for _, o in ME.PlayerGui:GetDescendants() do
		local button = (o:IsA("GuiButton") or o:IsA("TextBox")) and o
		if not button and (not o:IsA("TextLabel") or o:FindFirstAncestorWhichIsA("GuiButton")) then continue end
		local has, why = own(o), unseen(o)
		if button then
			for _, l in o:GetDescendants() do has ..= " " .. own(l) end
			if not string.find(has, "%S") then has = o.Name end
			if not why then there[has] = true end
		end
		has = ` {plain(has)} `
		local rank = if has == ` {want} ` then 6 elseif string.find(has, ` {want} `, 1, true) then 4 elseif plain(o.Name) == want then 2 else 0
		if rank == 0 then continue end
		if not button then
			rank -= 1
			local at = o.AbsolutePosition + o.AbsoluteSize / 2
			for _, b in ME.PlayerGui:GetGuiObjectsAtPosition(at.X, at.Y) do button = button or b:IsA("GuiButton") and b end
			why = why or not button and `no button is under these words. To click there all the same: --@ click {named(o)}`
		end
		if why and not (why == CUT and o:FindFirstAncestorWhichIsA("ScrollingFrame")) then
			wrong = wrong or `"{text}" is there, but {why}`
		elseif rank > best then
			best, hits = rank, { { o, button } }
		elseif rank == best then
			table.insert(hits, { o, button })
		end
	end
	if #hits == 1 then return hits[1][1], nil, hits[1][2] end
	if #hits == 0 then return nil, wrong or `no button says "{text}". On the screen: {some(there, want)}`, nil, next(there) == nil end
	local first, second = named(hits[1][1]), named(hits[2][1])
	return nil, `{#hits} buttons say "{text}". ` .. if first == second then `All are {first}: give yours a Name of its own in a client part, then click it by its path` else `Name one by its path: --@ click {first}, or {second}`
end

-- The thing at this path. A name may hold dots and several things may share one, so every way is tried; `far` is how far the best came.
local function by_path(from, path, far)
	for _, c in from:GetChildren() do
		if path == c.Name then return c end
		if string.sub(path, 1, #c.Name + 1) == c.Name .. "." then
			local x = by_path(c, string.sub(path, #c.Name + 2), far)
			if x then return x end
		end
	end
	if not far.path or #path < #far.path then far.from, far.path = from, path end
	return nil
end

local function aim(how, what)
	if how == "words" then return by_words(what) end
	local far, root, rest = {}, string.match(what, "^(%w+)%.?(.*)$")
	local x = by_path(if root == "Workspace" then workspace else ME.PlayerGui, rest, far)
	if not x then
		local there = {}
		for _, c in far.from:GetChildren() do there[c.Name] = true end
		return nil, `{named(far.from)} has no "{far.path}". It has: {some(there, string.lower(far.path))}`
	end
	if x:IsA("ClickDetector") then x = x.Parent end
	if x:IsA("GuiObject") or x:IsA("BasePart") or x:IsA("Model") then return x, nil, x end
	return nil, if x:IsA("ProximityPrompt") then `{named(x)} takes a key: --@ key {x.KeyboardKeyCode.Name} {x.HoldDuration + 0.2}s, within {x.MaxActivationDistance} studs of it` else `{named(x)} is a {x.ClassName}, that is nothing to click`
end

------------------------------------------------------------------------------------------------------------------- what he does

local function send(what, ...)
	INPUT.hand = INPUT.hand or UIS:CreateVirtualInput()
	local fine, e = pcall(INPUT.hand[what], INPUT.hand, ...)
	if not fine then fail(`Studio does not do this for a game: {e}`) end
end

-- Scrolls all frames around x so far that its middle comes into them.
local function bring(x)
	local o = x:FindFirstAncestorWhichIsA("ScrollingFrame")
	while o do
		local half = o.AbsoluteWindowSize / 2
		local off = x.AbsolutePosition + x.AbsoluteSize / 2 - o.AbsolutePosition - half
		if o.ScrollingEnabled and (math.abs(off.X) > half.X or math.abs(off.Y) > half.Y) then o.CanvasPosition += off end
		o = o:FindFirstAncestorWhichIsA("ScrollingFrame")
	end
end

-- `how` is "words" or "path". A menu that slides in or a lid that fades gets 3 seconds; a screen without any button still loads: `max`.
function INPUT.click(how, what, hover, max)
	local began, last = os.clock(), nil
	local x, why, button, none, at
	while true do
		x, why, button, none = aim(how, what)
		if x then
			why, at = unseen(x)
			if why == CUT then bring(x) end
			why = why and `{named(x)}: {why}`
		end
		local since = os.clock() - began
		if not why and last and ((at - last).Magnitude < 1 or since > 1) then break end
		if why and since > math.min(if none then max else 3, max * 0.9) then fail(why) end
		last = if why then nil else at
		task.wait()
	end
	send("SendMousePosition", at)
	task.wait()
	if hover then return "" end

	local gui, o, detector = x:IsA("GuiObject"), x, nil
	while not gui and not detector and o ~= workspace do
		detector, o = o:FindFirstChildWhichIsA("ClickDetector", o == x), o.Parent
	end
	local done, before = false, read(ME.PlayerGui, {})
	local signal = if detector then detector.MouseClick elseif button:IsA("GuiButton") then button.Activated else UIS.InputEnded
	local hook = signal:Connect(function() done = true end)
	send("SendMouseButton", at, LEFT, true)
	task.wait()
	send("SendMouseButton", at, LEFT, false)
	wait_for(0.5, function() return done or not button:IsDescendantOf(game) end)
	hook:Disconnect()
	if not done and button:IsDescendantOf(game) then
		local far = detector and ME.Character and (ME.Character:GetPivot().Position - x:GetPivot().Position).Magnitude
		fail(`the click came, but {named(button)} did not react` .. if far then `: the player stands {far // 1} studs away, its ClickDetector reaches {detector.MaxActivationDistance}`
			elseif gui and not button.Interactable then `: its Interactable is false`
			elseif UIS.MouseBehavior ~= Enum.MouseBehavior.Default then `: the game holds the mouse ({UIS.MouseBehavior})`
			else "")
	end
	if not button:IsA("GuiButton") then return "" end
	local fresh, gone
	wait_for(0.5, function()
		local now = read(ME.PlayerGui, {})
		fresh, gone = table.clone(now), table.clone(before)
		for s in before do fresh[s] = nil end
		for s in now do gone[s] = nil end
		return next(fresh) or next(gone)
	end)
	return `clicked {named(x)}. ` .. if next(fresh) then `New on the screen: {some(fresh, "")}` elseif next(gone) then `Gone from the screen: {some(gone, "")}` else "No word on the screen has changed"
end

function INPUT.key(name, seconds)
	local came, key = false, Enum.KeyCode[name]
	local hook = UIS.InputBegan:Connect(function(i) came = came or i.KeyCode == key end)
	send("SendKey", true, key)
	task.wait(seconds)
	send("SendKey", false, key)
	hook:Disconnect()
	if not came then fail(`the game has not seen {name}`) end
	return ""
end

function INPUT.type(text)
	local box, there = UIS:GetFocusedTextBox(), {}
	if not box then
		for _, o in ME.PlayerGui:GetDescendants() do
			if o:IsA("TextBox") and not unseen(o) then there[own(o)] = true end
		end
		fail(`no text box has the focus. Right: --@ click on one first. On the screen: {some(there, "")}`)
	end
	local was = box.Text
	send("SendTextInput", text)
	if not wait_for(0.5, function() return box.Text ~= was end) then fail(`{named(box)} takes no text{if box.TextEditable then "" else ": its TextEditable is false"}`) end
	return if string.find(box.Text, text, 1, true) then "" else `{named(box)} now says "{box.Text}"`
end
