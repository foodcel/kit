--@ job detour
--@ game players=0
--@ server
local ask = game:GetService("RunService").IsClient
return ask(game:GetService("RunService")), "must not run"
