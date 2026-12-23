-- Puts the camera where it has to stand, or finds which piece of the screen is meant. shot.rs sends it into the world that is looked at, with `OF` (a list of paths) before it.
-- It looks, hides the menus for the one picture, and puts everything back. It answers with JSON: { error } or { from, to, piece, say, first, whole }; piece = x, y, wide, high as shares of the view.
if _G.kit_back then _G.kit_back() end -- the last picture's, should its own trip have got lost
local GRID, MOST = 7, 1000 -- 7 x 7 rays for each thing and view; a model of more parts is measured by its first 1,000
local http, players = game:GetService("HttpService"), game:GetService("Players")
local me, camera = players.LocalPlayer, workspace.CurrentCamera
local gui = me and me:FindFirstChildOfClass("PlayerGui") or game:GetService("StarterGui")
local view = camera.ViewportSize
local out = { first = not _G.kit_drawn, say = {} }
_G.kit_drawn = true
local function no(...) error({ string.format(...) }, 0) end

-- The full name of a thing, with the account's name taken out: it must not get into an answer (F27).
local function called(o)
	local name = o:GetFullName()
	return me and (string.gsub(name, me.Name, "LocalPlayer")) or name
end

-- Finding ------------------------------------------------------------------------------------------------------------------------
-- Names may hold dots and spaces, siblings may share one: every child that fits is tried. Also gives the deepest one it reached, and the rest of the path.
local function find(at, rest, deep)
	if rest == "" then return at end
	if #rest < #deep.rest then deep.at, deep.rest = at, rest end
	local count = {}
	for _, c in at:GetChildren() do
		local name = c.Name
		if string.sub(rest, 1, #name) == name then
			count[name] = (count[name] or 0) + 1
			local n, behind = string.match(rest, "^%[(%d+)%](.*)", #name + 1)
			behind = behind or string.sub(rest, #name + 1)
			if (not n or tonumber(n) == count[name]) and (behind == "" or string.sub(behind, 1, 1) == ".") then
				local got = find(c, string.sub(behind, 2), deep)
				if got then return got end
			end
		end
	end
	return nil
end
-- 1: the same word but for capitals; 0: no two letters in common.
local function like(a, b)
	a, b = " " .. string.lower(a), " " .. string.lower(b)
	local same = 0
	for i = 1, #a - 1 do if string.find(b, string.sub(a, i, i + 1), 1, true) then same += 1 end end
	return same * 2 / (#a + #b - 2)
end
local function nearest(root, word)
	local best, had = {}, {}
	for _, o in root:GetDescendants() do
		if not had[o.Name] then
			had[o.Name] = true
			local n = like(o.Name, word)
			if n > 0.4 then table.insert(best, { n, o }) end
		end
	end
	table.sort(best, function(a, b) return a[1] > b[1] end)
	local names = {}
	for i = 1, math.min(3, #best) do names[i] = called(best[i][2]) end
	return #names > 0 and "Near it: " .. table.concat(names, ", ") or "Nothing there has a name like it"
end
local function thing(path)
	local p = string.gsub(path, "%[%s*[\"'](.-)[\"']%s*%]", ".%1")
	p = string.gsub(string.gsub(p, "^game%.", ""), "^workspace", "Workspace")
	local root, rest = game, p
	local mine, behind = string.match(string.gsub(p, "^Players%.LocalPlayer%.", ""), "^(%a+)%.?(.*)")
	if mine == "PlayerGui" then root, rest = gui, behind elseif mine == "Character" and me then root, rest = me.Character, behind end
	local deep = { at = root, rest = rest .. " " }
	local got = root and find(root, rest, deep)
	if got then
		local layer = got:IsA("LayerCollector") and got or got:FindFirstAncestorWhichIsA("LayerCollector")
		return layer and not layer:IsA("ScreenGui") and layer.Adornee or got -- words that hang on a thing in the world
	end
	local at = root and (deep.at == game and workspace or deep.at) or game
	no("There is no %s: %s has no %s. %s.", path, called(at), deep.rest, nearest(at, string.match(deep.rest, "^[^.%[]+") or deep.rest))
end

-- A piece of the screen ----------------------------------------------------------------------------------------------------------
local function draws(o)
	return o.BackgroundTransparency < 1 or (o:IsA("TextLabel") or o:IsA("TextButton") or o:IsA("TextBox")) and o.Text ~= "" or (o:IsA("ImageLabel") or o:IsA("ImageButton")) and o.Image ~= ""
end
local function rect(o, box)
	if o:IsA("GuiObject") then
		if not o.Visible then return end
		if draws(o) then
			local a, b = o.AbsolutePosition, o.AbsolutePosition + o.AbsoluteSize
			box.a, box.b = box.a and box.a:Min(a) or a, box.b and box.b:Max(b) or b
			return
		end
	end
	for _, c in o:GetChildren() do rect(c, box) end
end
local function piece(o, path)
	local up = o
	while up and up ~= game do
		if up:IsA("GuiObject") and not up.Visible then no("%s is not on the screen: %s.Visible is false.", path, called(up)) end
		if up:IsA("LayerCollector") and not up.Enabled then no("%s is not on the screen: %s.Enabled is false.", path, called(up)) end
		up = up.Parent
	end
	local box = {}
	if o:IsA("GuiObject") then box.a, box.b = o.AbsolutePosition, o.AbsolutePosition + o.AbsoluteSize else rect(o, box) end
	if not box.a then no("%s shows nothing on the screen now.", path) end
	local inset = game:GetService("GuiService"):GetGuiInset()
	local a, b = (box.a + inset):Max(Vector2.zero), (box.b + inset):Min(view)
	if b.X - a.X < 1 or b.Y - a.Y < 1 then no("%s is outside the screen: at %s, size %s, the screen is %s.", path, tostring(box.a), tostring(box.b - box.a), tostring(view)) end
	return { a.X / view.X, a.Y / view.Y, (b.X - a.X) / view.X, (b.Y - a.Y) / view.Y }
end

-- Things in the world ------------------------------------------------------------------------------------------------------------
local function parts(o, path)
	if not o:IsA("PVInstance") then o = o:FindFirstAncestorWhichIsA("BasePart") or o end -- a decal, a light, a SurfaceGui: the part that wears it
	if o ~= workspace and not o:IsDescendantOf(workspace) then no("%s is not in the world: nothing outside Workspace is drawn.", path) end
	local shown, all = {}, {}
	local function take(p)
		if p:IsA("BasePart") and not p:IsA("Terrain") then
			table.insert(all, p)
			if p.Transparency < 1 then table.insert(shown, p) end
		end
	end
	take(o)
	for _, p in o:GetDescendants() do take(p) end
	if #all == 0 then no("%s has no size: it is a %s without a part in it.", path, o.ClassName) end
	if #shown == 0 then table.insert(out.say, path .. " is invisible (Transparency 1)") end
	return o, #shown > 0 and shown or all
end
-- The box around parts, seen along the axes of `frame`: its middle and half its size.
local function around(list, frame)
	local lo, hi = Vector3.one * math.huge, -Vector3.one * math.huge
	for i = 1, #list, math.ceil(#list / MOST) do
		local c, s = frame:ToObjectSpace(list[i].CFrame), list[i].Size / 2
		local r, u, l = c.RightVector * s.X, c.UpVector * s.Y, c.LookVector * s.Z
		local half = r:Abs() + u:Abs() + l:Abs()
		lo, hi = lo:Min(c.Position - half), hi:Max(c.Position + half)
	end
	return frame * CFrame.new((lo + hi) / 2), (hi - lo) / 2
end
local function corners(cf, half, into)
	for x = -1, 1, 2 do for y = -1, 1, 2 do for z = -1, 1, 2 do table.insert(into, cf * (half * Vector3.new(x, y, z))) end end end
end
local TALL = math.tan(math.rad(camera.FieldOfView / 2))
local FLAT = TALL * view.X / view.Y
-- How much of a thing is in view: of the rays from the camera that would meet it, those that nothing stops. nil: rays do not meet it (CanQuery is off).
local function seen(it, eye)
	local x0, x1, y0, y1 = math.huge, -math.huge, math.huge, -math.huge
	for _, p in it.corners do
		local q = eye:PointToObjectSpace(p)
		local z = math.max(-q.Z, 0.1)
		x0, x1, y0, y1 = math.min(x0, q.X / z), math.max(x1, q.X / z), math.min(y0, q.Y / z), math.max(y1, q.Y / z)
	end
	local meets, free, by = 0, 0, {}
	for i = 1, GRID do for j = 1, GRID do
		local x, y = x0 + (x1 - x0) * (i - 0.5) / GRID, y0 + (y1 - y0) * (j - 0.5) / GRID
		local way = eye:VectorToWorldSpace(Vector3.new(x, y, -1).Unit * 10000)
		local hit = workspace:Raycast(eye.Position, way, it.only)
		if hit then
			meets += 1
			local others = RaycastParams.new()
			others.IgnoreWater = true
			local first = workspace:Raycast(eye.Position, way, others)
			for _ = 1, 5 do -- through glass and invisible walls
				if not first or first.Distance >= hit.Distance - 0.01 or first.Instance.Transparency < 0.5 then break end
				others:AddToFilter(first.Instance)
				first = workspace:Raycast(eye.Position, way, others)
			end
			if first and first.Distance < hit.Distance - 0.01 then
				local name = called(first.Instance)
				by[name] = (by[name] or 0) + 1
			elseif math.abs(x) <= FLAT and math.abs(y) <= TALL then
				free += 1
			end
		end
	end end
	local most
	for name, n in by do if not most or n > by[most] then most = name end end
	return meets > 0 and free / meets or nil, most
end
-- A camera that looks at `middle` along `way`, as near as it can be when the points shall fill the share `fill` of the picture.
local function stand(points, middle, way, fill)
	local look = CFrame.lookAt(Vector3.zero, -way)
	local far = 0.5
	for _, p in points do
		local q = look:VectorToObjectSpace(p - middle)
		far = math.max(far, math.abs(q.X) / (FLAT * fill) + q.Z, math.abs(q.Y) / (TALL * fill) + q.Z)
	end
	return look + middle + way * far
end
local function way(frame, side, up)
	local a, b = math.rad(side), math.rad(up)
	local flat = frame:VectorToWorldSpace(Vector3.new(math.sin(a), 0, -math.cos(a))) * Vector3.new(1, 0, 1)
	flat = flat.Magnitude > 0.1 and flat.Unit or Vector3.zAxis
	return flat * math.cos(b) + Vector3.yAxis * math.sin(b)
end
local function ways(things, frame, half)
	local list = {}
	for k, up in { 25, 50, 8 } do
		for _, side in { 35, -35, 145, -145, 90, -90, 0, 180 } do
			table.insert(list, { way(frame, side, up), 0.13 - 0.03 * k - 0.001 * #list })
		end
	end
	-- A sign or a door: straight from its front.
	local thin, broad = half.X < half.Z and "X" or "Z", half.X < half.Z and "Z" or "X"
	if #things == 1 and half[thin] < 0.2 * math.min(half.Y, half[broad]) then
		local to = frame:VectorToWorldSpace(thin == "X" and Vector3.xAxis or Vector3.zAxis)
		if math.abs(to.Y) < 0.5 then
			table.insert(list, { -to, 0.31 })
			table.insert(list, { to, 0.3 })
		end
	end
	return list
end
local function aim(list)
	local things, points, all = {}, {}, {}
	for i, path in list do
		local root, own = parts(thing(path), path)
		local only = RaycastParams.new()
		only.FilterType, only.FilterDescendantsInstances = Enum.RaycastFilterType.Include, own
		local it = { path = path, root = root, only = only, corners = {} }
		for _, d in root:GetDescendants() do -- something is to be read on it: its front is there
			if (d:IsA("Decal") or d:IsA("SurfaceGui")) and d.Parent:IsA("BasePart") then it.front = d.Parent.CFrame:VectorToWorldSpace(Vector3.fromNormalId(d.Face)) end
		end
		local cf, half = around(own, #list == 1 and root:GetPivot().Rotation or CFrame.identity)
		corners(cf, half, it.corners)
		corners(cf, half, points)
		table.move(own, 1, #own, #all + 1, all)
		things[i] = it
	end
	local frame = #list == 1 and things[1].root:GetPivot().Rotation or CFrame.identity
	local box, half = around(all, frame)
	local best
	for _, fill in { 0.67, 1, 1.7 } do -- nearer only where walls leave no room
		for _, w in ways(things, frame, half) do
			local eye = stand(points, box.Position, w[1], fill)
			local sum, least, shares, by = 0, 1, {}, {}
			for i, it in things do
				local s, who = seen(it, eye)
				shares[i], by[i] = s or -1, who or ""
				if it.front and it.front:Dot(eye.Position - it.root:GetPivot().Position) < 0 then sum -= 0.5 end
				sum += s or 1
				least = math.min(least, s or 1)
			end
			local worth = (sum / #things + least) / 2 + w[2]
			if not best or worth > best.worth then best = { worth = worth, eye = eye, least = least, shares = shares, by = by } end
		end
		if best.least > 0.5 then break end
	end
	for i, it in things do
		local share = best.shares[i]
		local said = share < 0 and "in the middle, rays do not meet it (CanQuery is off)" or string.format("%d %% in view", math.round(share * 100))
		table.insert(out.say, it.path .. " " .. said .. (share >= 0 and share < 0.9 and best.by[i] ~= "" and ", " .. best.by[i] .. " stands before it" or ""))
	end
	return best.eye, box.Position
end

-- Nothing was named: the camera as it stands, or the whole place when no ray from it meets anything.
local function whole()
	for x = -0.8, 0.8, 0.2 do for y = -0.8, 0.8, 0.4 do
		if workspace:Raycast(camera.CFrame.Position, camera.CFrame:VectorToWorldSpace(Vector3.new(x * FLAT, y * TALL, -1)) * 5000) then return nil end
	end end
	if not workspace:FindFirstChildWhichIsA("BasePart", true) then return nil end
	local _, all = parts(workspace, "This place")
	-- One lost part far away must not make the rest a dot: on each side of each axis the outermost 2 % do not count.
	for _, axis in { "X", "Y", "Z" } do
		table.sort(all, function(a, b) return a.Position[axis] < b.Position[axis] end)
		all = table.move(all, 1 + #all // 50, #all - #all // 50, 1, {})
	end
	local cf, half = around(all, CFrame.identity)
	local points = {}
	corners(cf, half, points)
	table.insert(out.say, "the whole place, because its own camera shows nothing")
	return stand(points, cf.Position, way(CFrame.identity, 35, 35), 0.9), cf.Position
end

-- Studio's own picture can aim, too, but a game that moves its camera in every frame wins against it, and a `Scriptable` one comes back as
-- `Custom` (measured). So we hold the camera; `BACK`, sent right behind the picture, gives it and the menus back. Without `Focus` the
-- camera of Edit turns by itself.
local function hold(eye, middle)
	local was, menus, order = {}, {}, { "CFrame", "Focus", "FieldOfView", "CameraSubject", "CameraType" }
	for _, k in order do was[k] = (camera :: any)[k] end
	for _, m in gui:GetChildren() do if m:IsA("ScreenGui") and m.Enabled then m.Enabled = false; table.insert(menus, m) end end
	local function set()
		if camera.CameraType ~= Enum.CameraType.Scriptable then camera.CameraType = Enum.CameraType.Scriptable end
		if not camera.CFrame:FuzzyEq(eye) then camera.CFrame, camera.Focus = eye, CFrame.new(middle) end
		if camera.FieldOfView ~= was.FieldOfView then camera.FieldOfView = was.FieldOfView end
	end
	set()
	local held = camera.Changed:Connect(set)
	_G.kit_back = function()
		held:Disconnect()
		for _, k in order do (camera :: any)[k] = was[k] end
		for _, m in menus do m.Enabled = true end
		_G.kit_back = nil
	end
end

local ok, wrong = pcall(function()
	local eye, middle
	if #OF == 0 then
		if not me then eye, middle = whole() end
	else
		local first = thing(OF[1])
		if first:IsA("GuiBase2d") and not first:FindFirstAncestorWhichIsA("BasePart") or first == gui then
			if #OF > 1 then no("A picture is a piece of the screen or things in the world: ask for %s in a shot of its own.", OF[1]) end
			out.piece = piece(first, OF[1])
		else
			eye, middle = aim(OF)
		end
	end
	if eye then hold(eye, middle) end
end)
if not ok then out.error = type(wrong) == "table" and wrong[1] or tostring(wrong) end
return http:JSONEncode(out)
