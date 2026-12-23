-- (d) a real map, whose game spawns nobody by itself
--@ server
return #workspace:GetDescendants(), #game.Players:GetPlayers(), game.Players.CharacterAutoLoads
--@ client
return #workspace:GetDescendants(), game:IsLoaded()
