-- (c) the real game, both sides
--@ edit
Instance.new("Part", workspace).Name = "Mine"
--@ server
return workspace:FindFirstChild("Mine") ~= nil, #game.Players:GetPlayers(), game.Players:GetPlayers()[1].Character ~= nil
--@ client
return game.Players.LocalPlayer.Character ~= nil, workspace:FindFirstChild("Mine") ~= nil
