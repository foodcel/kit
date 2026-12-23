kit do <what>... [job.luau]     runs jobs in Roblox Studio and answers. You never open, close or wait for a Studio.

kit do Town.rbxl <<'EOF'
--@ job does the laser open the door?
--@ edit
workspace.Laser.Enabled = true
--@ server max=20s until workspace.Door.Open.Value
return workspace.Door.Position
--@ shot of=Workspace.Door
--@ job how far and how smooth does W carry the player?
--@ client
return game.Players.LocalPlayer.Character:GetPivot().Position
--@ key W 5s measure
--@ client
return (game.Players.LocalPlayer.Character:GetPivot().Position - R[1]).Magnitude
EOF

<what> is a place file (.rbxl .rbxlx .rbx), a project folder (with default.project.json; it is built first), `blank`, or a job's number (j812) to go on with it. Several, like maps/*.rbxl: every job in each of them.
The text comes from standard input, from a file, or stands in the call: kit do Town.rbxl '--@ shot of=Workspace.Door'. In PowerShell use a file.
**A job is one question. Put all you want to know into one call, each as a job of its own:** every job gets its own fresh copy and its own Studio, they run side by side, ten take little longer than one.

A job is plain Luau cut into parts, each begun by a --@ line. They run in order; the first error ends this job, not the others. A FAIL brings the errors and a picture of the game by itself.
`return` puts a value into the answer (tables and vectors too), `print` a line. R[1] is what this job's first part returned; locals do not cross parts. Parts above the first --@ job line belong to every job.

--@ job title [in=Town2.rbxl]   begins a job (not needed for a single one)
--@ edit                      code in the place before the game runs; the game starts with these changes
--@ server                    code on the server of the running game
--@ client                    code on the player's side. onscreen(x) there: can the player see the middle of x?
--@ server until <Luau>       waits until this is true (an error in it counts as not yet), then runs the code under it, if any. Same for client
--@ key W 2s                  holds a key         --@ type hello world      text into the focused box
--@ click "Buy"               scrolls to the button with these words, clicks it, waits until the game has answered. Or by path: --@ click PlayerGui.Shop.Buy     --@ hover works the same
--@ wait 3s
--@ shot name of=Workspace.A,Workspace.B     a picture with these things in view; of a menu's part (of=PlayerGui.Shop): that piece of the screen. Without of=: what the player sees, or the place if no game runs. to=file.png; light: true light and shadow (10 s longer)
--@ noerrors                  fails if the game logged an error since its start (the answer lists errors anyway)
--@ save                      keeps what the edit parts changed, in the place file; --@ save out.rbxl in another file (for a project: the built place). Done at the end, only if every part passed; refused if somebody else changed that file meanwhile
--@ keep                      the game stays for 2 minutes after the answer, so that your next call can go on in it when you must look first: kit do j812 '--@ click "Next"'. Later than that, kit plays j812 once more and then your new parts. After you changed the file or project yourself, send a new job instead
--@ diff other.rbxl           what differs between the two
--@ test [name]               a project's specs, all or those whose name contains it
--@ pull edited.rbxl [dry]    takes Studio edits back into the project's files; dry only names them
--@ publish 123456 [draft]    sends the tested place live to that place id (draft: saved there, not live), after the owner's yes on his board
--@ cloud 123456              code on a server of Roblox, in the saved version of that place, with the game's real saved data; also after his yes
--@ studio <tool> {json}      any other tool of Studio's own agent link, by its name

The first server, client, key, type, click, hover or game line starts the real game and waits until the player is in it. Game time is real time.
--@ game players=2 size=844x390     only for more players or a phone's screen. player=2 on a line means the second player, else it is the first. Another game line starts the game again
A copy's game cannot reach the web or saved data; --@ game web lets its scripts use the web.
Every part takes max=60s (default 30s, up to 30m), try (its error does not end the job) and measure (frame times meanwhile).

kit wait j812 | kit stop j812 | kit list

Answer: line 1 counts, then a block per job: OK | FAIL your code or test, with line and reason | BAD the call is wrong, nothing ran | WAIT not done after 50 s, or it needs the owner's yes: kit wait gives the rest | BROKEN Studio failed three times, your files are as before.
