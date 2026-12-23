kit do <what>... [job.luau]     runs jobs in Roblox Studio and answers. You never open, close or wait for a Studio.

kit do Town.rbxl <<'EOF'
--@ job does the laser open the door?
--@ server workspace.Laser.Enabled = true
--@ server until workspace.Door.Open.Value max=20s
--@ shot of=Workspace.Door
--@ job how far and how smooth does W carry the player?
--@ client return game.Players.LocalPlayer.Character:GetPivot().Position
--@ key W 5s measure
--@ client
local way = (game.Players.LocalPlayer.Character:GetPivot().Position - R[1]).Magnitude
assert(way > 5, "it stands still")
return way
EOF

<what>: a place file (.rbxl .rbxlx .rbx), a project folder (default.project.json; built first), `blank`, or a job's number (j812) to go on with it. Several, like maps/*.rbxl: every job in each.
Jobs come from standard input, a file, or the call: kit do Town.rbxl '--@ shot of=Workspace.Door'. In PowerShell use a file.
**A job is one question. Put all you want to know into one call, each as a job of its own:** every job gets a fresh copy and a Studio of its own, side by side.

--@ lines cut a job into parts. They run in order; the first error ends this job, not the others. Luau stands behind or under edit, server and client (under cloud), nowhere else. It runs at once: what the game does later (a map loads, a gui or a hat appears) needs `until`. `return` puts its values into the answer, `print` a line. A failed `assert` fails the job, a returned false does not. R[1] is what this job's first part returned; locals do not cross parts.

--@ job title
--@ edit  changes the place before the game runs
--@ server, --@ client  code in the running game, like a script of its own; tests go here. onscreen(x) in client: can the player see the middle of x?
--@ server until <Luau>  waits until this is true (an error counts as not yet), then runs the code under it; FAIL when max is over. Same for client
--@ key W 2s  holds a key
--@ type hello world  text into the focused box
--@ click "Buy"  looks 3 s for the button with these words, scrolls to it, clicks, waits for the game's answer. Or by path: --@ click PlayerGui.Shop.Buy. --@ hover: the same
--@ wait 3s
--@ shot [name] [of=Workspace.A,Workspace.B] [to=file.png] [light]  a picture of what the player sees, or of the place if no game runs; the answer names the file. of= aims the camera at these things, without menus (to see one alone, destroy the rest in an edit part), or cuts out a piece of the screen (of=PlayerGui.Shop). light: true light and shadow, 10 s longer
--@ noerrors  fails if the game logs an error, wherever this line stands (the answer lists errors anyway)
--@ save [out.rbxl]  keeps what the edit parts changed, in the place file or another one
--@ keep  the game stays 2 minutes (when others wait: at least 30 s) for a call that must look first: kit do j812 '--@ click "Next"'. After that, kit plays j812 again first
--@ diff other.rbxl  what differs between the two
--@ pull edited.rbxl [dry]  takes Studio edits back into the project's files; dry only names them
--@ publish 123456 [draft]  sends the place live to that place id (draft: saved there, not live), after the owner's yes on his board
--@ cloud 123456  code on a server of Roblox, with that game's real saved data; also after his yes
--@ studio <tool> {json}  any other tool of Studio's own agent link
--@ game [players=2] [size=844x390] [web]  for more players, a phone's screen, or a game that needs the web (a copy reaches neither web nor saved data). players=0: the server alone, 4 times lighter, right for tests of server code

save and publish happen at the end, only if every part passed. edit stands above all that needs the game: the first such line, a wait too, starts it and waits until its players are in.
Any line takes at its end: max=60s (default 30s, up to 30m), try (its error is shown, but ends nothing), measure (frame times meanwhile), player=2 (the second player, shot too).

kit wait j812 | kit stop j812 | kit list

Answer: line 1 counts, then a block per job: OK | FAIL your code or test, with line and reason | BAD the call is wrong, nothing ran | WAIT not done after 50 s, or it needs the owner's yes: kit wait gives the rest | BROKEN Studio failed three times, your files are as before.
