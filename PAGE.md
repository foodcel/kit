kit do <what>... [job.luau]     runs jobs in Roblox Studio and answers.
<what> is a place file (.rbxl .rbxlx .rbx), a project folder (with default.project.json; it is built first), `blank`, or a job's number (j812) to go on with it. Several, like maps/*.rbxl: the same job in each.
The job text comes from the file, from standard input (<<'EOF'), or stands in the call: kit do Town.rbxl '--@ shot of=Workspace.Door'. In PowerShell use a file.
Every job runs on its own fresh copy, in a Studio of its own. You never open, close or wait for one. **Send all you want to know in one call: its jobs run side by side, ten take little longer than one.**

A job is plain Luau cut into parts. A line that starts with --@ begins a part; every action needs its own --@ line. Parts run in order, the first error ends that job, not the others.
`return` puts a value into the answer (tables and vectors too), `print` a line. Later parts read a value by the part's number: R[2] is what the second part returned. Locals do not cross parts.

--@ job red door in=Town2.rbxl     begins another job, with its title; in= only when it needs another place. What stands above the first one is put in front of all of them
--@ edit                      code in the place before the game runs; the game then starts with these changes
--@ server                    code on the server of the running game
--@ client                    code on the player's side. onscreen(x) there: can the player see the middle of x (parents visible, not cut off by a list, not covered)?
--@ server until <Luau>       waits until this is true (an error in it counts as not yet), then runs the code under it, if any. Same for client
--@ key W 2s                  holds a key         --@ type hello world      text into the focused box
--@ click "Buy"               scrolls to the button with these words, waits until it can be seen, clicks it, waits until the game has answered. Or a path: --@ click PlayerGui.Shop.Buy     --@ hover works the same
--@ wait 3s
--@ shot name of=Workspace.A,Workspace.B     aims the camera at these things for the picture, all in view, without the game's menus. Without of=: the player's screen, wherever the player looks, or the place if no game runs. to=file.png; light shows true light and shadow (10 s longer)
--@ noerrors                  fails if the game logged an error since its start (the answer lists errors anyway)
--@ save                      keeps what the edit parts changed, in the place file. --@ save out.rbxl writes another file (for a project: the built place). Happens at the end, only if every part passed; refused if somebody else changed that file meanwhile
--@ keep                      the running game waits up to 2 minutes for your next call, also after a FAIL. For a step that depends on what you see: kit do j812 runs only the new parts in it. Is it gone, j812 is played again from its start and then come the new parts; line 1 says so. Did you change the file or project yourself, send a whole new job
--@ diff other.rbxl           what differs between the two
--@ test [name]               a project's specs, all or those whose name contains it
--@ pull edited.rbxl [dry]    takes Studio edits back into the project's files; dry only names them
--@ publish 123456 [draft]    sends the tested place live to that place id; draft: saved there, not live
--@ cloud 123456              code on a server of Roblox, in the saved version of that place. It writes the game's real saved data
--@ studio <tool> {json}      any other tool of Studio's own agent link, by its name

The first server, client, key, type, click, hover or game line starts the real game and waits until every player is in and has a character; only then the part's own time begins. Game time is real time.
--@ game players=2 size=844x390     only for more players or a phone's screen. player=2 on a line means the second player, else it is the first. Another game line starts the game again: so one job can look at several screens
A copy's game cannot reach the web or saved data. --@ game web lets its scripts use the web.
Options stand anywhere on the line before until: --@ server max=90s until <Luau>. Every part takes max=60s (default 30s, up to 30m), try (its error does not end the job), measure (frame times while it runs: --@ key W 10s measure).

kit wait j812 | kit stop j812 | kit list

Answer: line 1 counts, then one block per job: OK | FAIL your code or test, with line and reason | BAD the call is wrong, nothing ran | WAIT still going after 50 s, or publish and cloud wait for the owner's yes: kit wait gives the rest | BROKEN Studio failed three times, your files are as before.
