kit do <what>... [job.luau]     runs jobs in Roblox Studio. You never open, close or wait for a Studio.

kit do Town.rbxl <<'EOF'
--@ job does the laser open the door?
--@ server workspace.Laser.Enabled = true
--@ server until workspace.Door.Open.Value max=20s
--@ shot of=Workspace.Door
--@ job how far and how smooth does W carry me?
--@ client return game.Players.LocalPlayer.Character:GetPivot().Position
--@ key W 5s measure
--@ client
local way = game.Players.LocalPlayer.Character:GetPivot().Position - R[1]
return way.Magnitude
EOF

<what>: a place file, a project (folder or *.project.json, built first), `blank`, or j812 to go on with that job. Several (maps/*.rbxl): every job in each.
Jobs come from stdin, a file, or the call: kit do Town.rbxl '--@ tree'. In PowerShell use a file.
**Ask all you want to know in one call, each question as its own job:** they run side by side, each in a fresh copy.

--@ lines cut a job into parts. They run in order; the first error ends the job. Luau runs at once: what comes later (a map loads, a gui appears) needs `until`. `return`, `print` and every error of the game go into the answer. A failed `assert` or a returned { ok = false } fails the job, `false` does not. R[1] is what the job's first part returned (a click or shot counts, too); locals do not cross parts.

--@ job title
--@ tree  alone, as first job: names, classes, values, texts, the scripts as files
--@ edit  reads or changes the place before the game runs
--@ server, --@ client  code in the running game; tests go here. No part needs a player? --@ game players=0 above them is 3 times faster. In client, onscreen(x) returns true if the player sees x, or false and why
--@ server until <Luau>  waits until this is true (an error is a not yet), then runs the code under it. client too
--@ key W 2s  holds a key. --@ type hello world  writes into the focused box. --@ wait 3s
--@ click "Buy"  the button with these words, or a path (PlayerGui.Shop.Buy); scrolls to it, waits for the game's answer. --@ hover: the same
--@ shot [name] [of=Workspace.A,Workspace.B] [to=file.png]  a picture of what the player sees, or of the place if no game runs. of= aims at these things (Character: the player) without menus, or cuts out a gui (of=PlayerGui.Shop). With to= in full size
--@ noerrors  fails if the game logs an error
--@ save [out.rbxl]  keeps what edit changed, in the place file or another
--@ keep  a game of one player stays 2 minutes for a call that must look first: kit do j812 '--@ click "Next"'. Later, j812 is played again first (its own place copy stays an hour; after that, the file if unchanged)
--@ diff other.rbxl  what differs
--@ pull edited.rbxl [dry]  takes Studio edits back into the project; dry only names them
--@ publish 123456 [draft]  sends the place live to that place id (draft: only saves it there). --@ cloud 123456  code on a Roblox server, with real saved data. Both wait for the owner's yes
--@ studio insert_asset {"assetId": 123}  a tool of Studio's own MCP; a wrong name lists them
--@ game [players=2] [size=844x390] [web]  more players, a screen of another size (a phone, with touch), or the web (a copy reaches neither web nor saved data)

The first line that needs the game starts it and waits for the players. edit stands above it, save and publish last: they need every part to pass.
Any line takes at its end: max=60s (default 30s, up to 30m), try (its error ends nothing), measure (frame times meanwhile), player=2.

kit wait j812 j813 | kit stop j812 | kit list

Answers: OK | FAIL your code or test | BAD the call, nothing ran | WAIT not done after 50 s, or it needs the owner's yes | BROKEN Studio failed for good, your files are untouched.
