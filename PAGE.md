kit do <what>... [job.luau]     runs jobs in Roblox Studio and answers. You never open, close or wait for a Studio.

kit do Town.rbxl <<'EOF'
--@ job does the laser open the door?
--@ server
workspace.Laser.Enabled = true
--@ server until workspace.Door.Open.Value max=20s
--@ shot of=Workspace.Door
--@ job how far and how smooth does W carry the player?
--@ client
return game.Players.LocalPlayer.Character:GetPivot().Position
--@ key W 5s measure
--@ client
local way = (game.Players.LocalPlayer.Character:GetPivot().Position - R[1]).Magnitude
assert(way > 5, "it stands still")
return way
EOF

<what> is a place file (.rbxl .rbxlx .rbx), a project folder (with default.project.json; it is built first), `blank`, or a job's number (j812) to go on with it. Several, like maps/*.rbxl: every job in each of them.
The text comes from standard input, from a file, or stands in the call: kit do Town.rbxl '--@ shot of=Workspace.Door'. In PowerShell use a file.
**A job is one question. Put all you want to know into one call, each as a job of its own:** every job gets its own fresh copy and its own Studio, side by side.

--@ lines cut a job into parts. They run in order; the first error ends this job, not the others. Code is plain Luau and stands only under edit, server, client and cloud (short code also behind them: --@ server return 1). It runs at once: what the game does later (a map loads, a gui or a hat appears) needs `until`. `return` puts its values into the answer, `print` a line. A failed `assert` fails the job, a returned false does not. R[1] is what this job's first part returned; locals do not cross parts.

--@ job title
--@ edit                      changes the place before the game runs
--@ server     --@ client     code in the running game, like a script of its own; tests go here. onscreen(x) in client: can the player see the middle of x?
--@ server until <Luau>       waits until this is true (an error in it counts as not yet), then runs the code under it, if any; FAIL when max is over. Same for client
--@ key W 2s                  holds a key         --@ type hello world      text into the focused box
--@ click "Buy"               scrolls to the button with these words, clicks it, waits until the game has answered. Or by path: --@ click PlayerGui.Shop.Buy     --@ hover works the same
--@ wait 3s
--@ shot [name] [of=Workspace.A,Workspace.B] [to=file.png] [light]     a picture. of= turns the camera to these things, without menus (the rest stays visible: destroy it in an edit part to see one thing alone), or cuts out a piece of the screen (of=PlayerGui.Shop); without it: what the player sees, or the place if no game runs. light: true light and shadow, 10 s longer
--@ noerrors                  the job fails if the game logs an error at any time (the answer lists errors anyway)
--@ save [out.rbxl]           keeps what the edit parts changed, in the place file or in another one
--@ keep                      the game stays for 2 minutes after the answer (30 s when others wait), for a next call that must look first: kit do j812 '--@ click "Next"'. Later than that, kit plays j812 once more and then your new parts. After you changed the file or project yourself, send a new job instead
--@ diff other.rbxl           what differs between the two
--@ pull edited.rbxl [dry]    takes Studio edits back into the project's files; dry only names them
--@ publish 123456 [draft]    sends the place live to that place id (draft: saved there, not live), after the owner's yes on his board
--@ cloud 123456              code on a server of Roblox, with that game's real saved data; also after his yes
--@ studio <tool> {json}      any other tool of Studio's own agent link, by its name

save and publish happen at the end, only if every part passed.
The first server, client, key, type, click, hover, wait or game line starts the real game (else noerrors does) and waits until its players are in; edit stands above it.
--@ game [players=2] [size=844x390] [web]     for more players, a phone's screen, or a game that needs the web (a copy reaches neither web nor saved data). player=2 on any line, shot too, means the second player. players=0 is the server alone, nobody joins: 4 times lighter, right for tests of server code
Any part takes max=60s (default 30s, up to 30m), try (its error does not end the job) and measure (frame times meanwhile).

kit wait j812 | kit stop j812 | kit list

Answer: line 1 counts, then a block per job: OK | FAIL your code or test, with line, reason and errors; a failed click or until brings a picture too | BAD the call is wrong, nothing ran | WAIT not done after 50 s, or it needs the owner's yes: kit wait gives the rest | BROKEN Studio failed three times, your files are as before.
