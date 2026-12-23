kit do <what>... [job.luau]     runs jobs in Roblox Studio and answers. You never open, close or wait for a Studio.

kit do Town.rbxl <<'EOF'
--@ job does the laser open the door?
--@ server workspace.Laser.Enabled = true
--@ server until workspace.Door.Open.Value max=20s
--@ shot of=Workspace.Door
--@ job how far and how smooth does W carry him?
--@ client return game.Players.LocalPlayer.Character:GetPivot().Position
--@ key W 5s measure
--@ client
local way = game.Players.LocalPlayer.Character:GetPivot().Position - R[1]
assert(way.Magnitude > 5, "he stands still")
return way.Magnitude
EOF

<what>: a place file (.rbxl .rbxlx .rbx), a project folder (built first), `blank`, or j812 to go on with that job. Several, like maps/*.rbxl: every job in each.
Jobs come from standard input, a file, or the call: kit do Town.rbxl '--@ tree'. In PowerShell use a file.
**A job is one question. Put all you want to know into one call, each as a job of its own:** each gets a fresh copy and a Studio, side by side.

--@ lines cut a job into parts. They run in order; the first error ends this job, not the others. Luau stands behind or under edit, server, client and cloud, nowhere else. It runs at once: what the game does later (a map loads, a gui or a hat appears) needs `until`. `return` and `print` go into the answer. A failed `assert` fails the job, a returned false does not. R[1] is what this job's first part returned (a click or a shot counts as a part, too); locals do not cross parts.

--@ job title
--@ tree  what is in the place, at once and without a Studio: names, classes, values, texts, scripts. Their code lies as files where the answer says. Begin with it
--@ edit  changes the place before the game runs
--@ server, --@ client  code in the running game, like a script of its own; tests go here. No part needs a player? --@ game players=0 above them is 3 times faster. In client, onscreen(x) tells if the player sees the middle of x
--@ server until <Luau>  waits until this is true (an error is a not yet), then runs the code under it; FAIL after max. client too
--@ key W 2s  holds a key. --@ type hello world  writes into the focused box. --@ wait 3s
--@ click "Buy"  the button with these words, or a path (PlayerGui.Shop.Buy); scrolls to it, waits for the game's answer. --@ hover: the same
--@ shot [name] [of=Workspace.A,Workspace.B] [to=file.png]  a picture of what the player sees; of the place, if no game runs. of= aims at these things (Character: the player), without menus (what stands around them stays), or cuts out a piece of the screen (of=PlayerGui.Shop)
--@ noerrors  fails if the game logs an error, wherever this stands (errors are listed anyway)
--@ save [out.rbxl]  keeps what the edit parts changed, in the place file or another one
--@ keep  the game stays up to 2 minutes for a call that must look first: kit do j812 '--@ click "Next"'. Later, kit plays j812 again first
--@ diff other.rbxl  what differs between the two
--@ pull edited.rbxl [dry]  takes Studio edits back into the project's files; dry only names them
--@ publish 123456 [draft]  sends the place live to that place id (draft: only saved there). --@ cloud 123456  code on a server of Roblox, with that game's real saved data. Both wait for the owner's yes on his board
--@ studio insert_asset {"assetId": 123}  a tool of Studio's own agent link that stays inside the copy; a wrong name lists them all
--@ game [players=2] [size=844x390] [web]  more players, a phone's screen, or the web (a copy reaches neither web nor saved data). players=0: the server alone

The first line that needs the game (a wait too, a shot not) starts it and waits until its players are in; edit stands above it. save and publish come last, only if every part passed.
Any line takes at its end: max=60s (default 30s, up to 30m), try (its error is shown, but ends nothing), measure (frame times meanwhile), player=2 (the second player, shot too).

kit wait j812 | kit stop j812 | kit list

Answer: line 1 counts, then a block per job: OK | FAIL your code or test, with line and reason | BAD the call is wrong, nothing ran | WAIT not done after 50 s, or it needs the owner's yes: kit wait gives the rest | BROKEN Studio failed three times, your files are as before.
