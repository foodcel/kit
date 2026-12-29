--@ job does the laser open the door?
--@ server
workspace.Laser.Enabled = true
--@ server until workspace.Door.Open.Value max=20s
--@ shot of=Workspace.VaultLeft,Workspace.VaultRight,Workspace.VaultTop to=door.png

--@ job how far and how smooth does W carry me?
--@ client return game.Players.LocalPlayer.Character:GetPivot().Position
--@ key W 3s measure
--@ client
local way = game.Players.LocalPlayer.Character:GetPivot().Position - R[1]
return way.Magnitude
--@ shot to=walk.png
