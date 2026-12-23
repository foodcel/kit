-- A small game with a menu, a shop, a box, a lever and a desk, played as a player does. It counts by itself what reaches it.
--@ edit
game.Players.CharacterAutoLoads = false
for _, o in workspace:GetChildren() do if o.ClassName ~= "Terrain" and o.ClassName ~= "Camera" then o:Destroy() end end
local function new(class, parent, props) local x = Instance.new(class) for k, v in props do x[k] = v end x.Parent = parent return x end
local RS = game.ReplicatedStorage
new("RemoteEvent", RS, { Name = "Did" })
new("Part", workspace, { Name = "Floor", Anchored = true, Size = Vector3.new(400, 1, 400), Position = Vector3.new(0, -0.5, 0) })
new("SpawnLocation", workspace, { Anchored = true, Size = Vector3.new(6, 1, 6), Position = Vector3.new(0, 0.5, 0) })
local lever = new("Part", workspace, { Name = "Lever", Anchored = true, Size = Vector3.new(3, 3, 3), Position = Vector3.new(8, 3, -14) })
new("ClickDetector", lever, { MaxActivationDistance = 60 })
local desk = new("Part", workspace, { Name = "Desk", Anchored = true, Size = Vector3.new(3, 3, 3), Position = Vector3.new(-6, 1.5, -4) })
new("ProximityPrompt", desk, { ActionText = "Open", ObjectText = "Desk", HoldDuration = 0.5, MaxActivationDistance = 14 })
new("Part", workspace, { Name = "Wall", Anchored = true, Size = Vector3.new(30, 12, 1), Position = Vector3.new(-30, 6, -30) })
new("Part", workspace, { Name = "Hidden", Anchored = true, Size = Vector3.new(2, 2, 2), Position = Vector3.new(-30, 3, -40) })
-- a menu, a shop, a box: cloned to the player by his own script, because nothing comes from StarterGui before he spawns
local menu = new("ScreenGui", RS, { Name = "Menu", ResetOnSpawn = false })
new("TextButton", menu, { Name = "Play", Text = "Play", Size = UDim2.fromOffset(200, 60), Position = UDim2.new(0.5, -100, 0.5, -30) })
local shop = new("ScreenGui", RS, { Name = "Shop", ResetOnSpawn = false, Enabled = false })
local list = new("ScrollingFrame", shop, { Name = "List", Size = UDim2.fromOffset(300, 200), Position = UDim2.fromOffset(40, 100), CanvasSize = UDim2.fromOffset(0, 30 * 50) })
new("UIListLayout", list, { SortOrder = "LayoutOrder" })
for i = 1, 30 do
	local row = new("Frame", list, { Name = "Row" .. i, LayoutOrder = i, Size = UDim2.new(1, 0, 0, 50) })
	new("TextButton", row, { Name = "Buy", Text = if i == 9 or i == 21 then "Gift" else "Item " .. i, Size = UDim2.fromOffset(120, 40) })
end
local under = new("TextButton", shop, { Name = "Under", Text = "Secret", Size = UDim2.fromOffset(120, 40), Position = UDim2.fromOffset(500, 100) })
new("Frame", shop, { Name = "Lid", ZIndex = 5, Size = UDim2.fromOffset(160, 80), Position = UDim2.fromOffset(480, 80), BackgroundColor3 = Color3.new(1, 0, 0) })
new("TextButton", shop, { Name = "Gone", Text = "Admin", Visible = false, Size = UDim2.fromOffset(120, 40), Position = UDim2.fromOffset(500, 200) })
new("TextButton", shop, { Name = "Off", Text = "Sold out", Interactable = false, Size = UDim2.fromOffset(120, 40), Position = UDim2.fromOffset(500, 250) })
new("TextButton", shop, { Name = "Far", Text = "Far away", Size = UDim2.fromOffset(120, 40), Position = UDim2.new(1, 50, 0, 100) })
new("TextLabel", shop, { Name = "Gold", Text = "Gold: 0", Size = UDim2.fromOffset(120, 40), Position = UDim2.fromOffset(700, 100) })
local tile = new("ImageButton", shop, { Name = "Tile", Size = UDim2.fromOffset(120, 40), Position = UDim2.fromOffset(700, 150) })
new("TextLabel", tile, { Text = "<b>Big</b> Sale", RichText = true, Size = UDim2.fromScale(1, 1) })
new("TextBox", shop, { Name = "Code", Text = "", PlaceholderText = "Enter code", Size = UDim2.fromOffset(200, 40), Position = UDim2.fromOffset(700, 200) })
new("TextButton", shop, { Name = "Tip", Text = "Info", Size = UDim2.fromOffset(120, 40), Position = UDim2.fromOffset(700, 250) })
new("LocalScript", game.StarterPlayer.StarterPlayerScripts, { Name = "Counts", Source = [[
local RS, me = game.ReplicatedStorage, game.Players.LocalPlayer
local did = RS:WaitForChild("Did")
local function count(name, x) did:FireServer(name, x) end
local menu, shop = RS:WaitForChild("Menu"):Clone(), RS:WaitForChild("Shop"):Clone()
menu.Play.Activated:Connect(function() count("Play") menu.Enabled = false shop.Enabled = true end)
for i = 1, 30 do shop.List["Row" .. i].Buy.Activated:Connect(function() count("Row" .. i) end) end
for _, n in {"Under", "Off", "Tile", "Tip", "Gone", "Far"} do shop[n].Activated:Connect(function() count(n) end) end
shop.Tip.MouseEnter:Connect(function() count("Hover") end)
shop.Code.FocusLost:Connect(function(enter) count("Code", shop.Code.Text .. "/" .. tostring(enter)) end)
menu.Parent, shop.Parent = me.PlayerGui, me.PlayerGui
workspace:WaitForChild("Lever"):WaitForChild("ClickDetector").MouseClick:Connect(function() count("LeverLocal") end)
workspace:GetAttributeChangedSignal("Row1"):Connect(function() shop.Gold.Text = "Gold: " .. workspace:GetAttribute("Row1") end)
game.UserInputService.InputBegan:Connect(function(i) if i.KeyCode == Enum.KeyCode.G then count("G") end end)
]] })
new("Script", game.ServerScriptService, { Name = "Server", Source = [[
local function count(name, x) workspace:SetAttribute(name, (workspace:GetAttribute(name) or 0) + 1) if x then workspace:SetAttribute(name .. "Says", x) end end
game.ReplicatedStorage.Did.OnServerEvent:Connect(function(who, name, x) count(name, x) if name == "Play" then who:LoadCharacter() end end)
workspace.Lever.ClickDetector.MouseClick:Connect(function() count("Lever") end)
workspace.Desk.ProximityPrompt.Triggered:Connect(function() count("Desk") end)
]] })
--@ job one pass: each click, key, text and hover arrives exactly once
--@ client
--@ click "Play"
--@ client until game.Players.LocalPlayer.Character
--@ client until workspace.CurrentCamera.CameraSubject
local shop = game.Players.LocalPlayer.PlayerGui.Shop
return onscreen(shop.Tip), select(2, onscreen(shop.Under)), onscreen(workspace.Lever), select(2, onscreen(workspace.Hidden))
--@ click "Item 1"
--@ server
return workspace:GetAttribute("Row1")
--@ click "item 28" measure
--@ click PlayerGui.Shop.List.Row9.Buy
--@ click "Big Sale"
--@ hover "Info"
--@ click "Enter code"
--@ type hello wörld
--@ key Return
--@ click Workspace.Lever
--@ key E 0.8s
--@ key G
--@ client
return game.Players.LocalPlayer.Character:GetPivot().Position
--@ key W 1s measure
--@ client
local way = (game.Players.LocalPlayer.Character:GetPivot().Position - R[18]).Magnitude
assert(way > 5, "it stands still") return way
--@ wait 1s measure
--@ server measure
task.wait(0.5) while os.clock() % 1 < 0.2 do end
--@ server
local all, wrong = workspace:GetAttributes(), {}
for _, n in { "Play", "Row1", "Row28", "Row9", "Tile", "Hover", "Code", "Lever", "LeverLocal", "Desk", "G" } do if all[n] ~= 1 then table.insert(wrong, n .. "=" .. tostring(all[n])) end end
assert(#wrong == 0, "not once: " .. table.concat(wrong, ", "))
assert(all.CodeSays == "hello wörld/true", all.CodeSays)
return all
--@ job each wrong target says what is there instead
--@ click "Pley" try
--@ click "Play"
--@ click "Gift" try
--@ click "Secret" try
--@ click "Admin" try
--@ click "Sold out" try
--@ click "Far away" try
--@ click "Gold: 0" try
--@ click "PlayerGui.Shop.Lst.Row1" try
--@ click "Workspace.Hidden" try
--@ click "Workspace.Desk.ProximityPrompt" try
--@ type nothing has the focus
--@ job the rest of the wrong ones
--@ click "Play"
--@ key Escape try
--@ client until game.Players.LocalPlayer.Character
--@ server
workspace.Lever.ClickDetector.MaxActivationDistance = 2
--@ click "Workspace.Lever" try
--@ click "Itm 2" try
--@ server
return workspace:GetAttributes()
