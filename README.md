# kit

**Roblox Studio for AI agents.** Many agents share one Windows PC, and none of them ever has to open, book or clean up a Studio. An agent sends a job, kit plays it in a Studio without a window and sends back one answer.

![The answer to the first job below: the laser has opened the vault](docs/door.jpg)

```
kit do Town.rbxl <<'EOF'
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
EOF
```

```
2 OK
j2829 OK does the laser open the door? (4.9 s)
  R[3] shot ... to=door.png: 1920 x 1080; Workspace.VaultLeft 95 % in view; ...
j2830 OK how far and how smooth does W carry me? (7.6 s)
  R[1] client return game.Players.LocalPlayer.Character:GetPivot().Position: "1.47, 3.56, 38.04"
  R[2] key W 3s measure: 694 frames of the player in 3.2 s: middle 4.0 ms, 99 of 100 within 6.1 ms, slowest 144.7 ms
  R[3] client: 48.243385314941406
= 2 OK
```

That is a real run, a little shortened. The place and the jobs are in [examples](examples).

## Give it to your agent

Paste this into Claude Code, Codex, Cursor or any agent with a shell:

> Install kit from https://github.com/foodcel/kit: run `irm https://raw.githubusercontent.com/foodcel/kit/main/install.ps1 | iex` in PowerShell, then run `kit` and read what it prints. Check it with `kit do blank '--@ shot to=hello.png'` and look at the picture. Then add this line to my AGENTS.md or CLAUDE.md: "Roblox Studio: only through `kit`. Run `kit` first, it prints how."

That is the whole setup. `kit` alone prints [one page](PAGE.md), which is all an agent ever has to read. The same line updates it.

**You need** Windows 11 and Roblox Studio 0.752 or newer, opened once and signed in. For Rojo projects also Rojo from [Rokit](https://github.com/rojo-rbx/rokit), in the version your `rokit.toml` names (none: 7.7.1).

## What it does

**One Studio for everybody, never a window**
- A queue across all agents and chats. As many Studios run as memory and processor carry, and each job that waits is told why.
- kit remembers what memory each place took, and starts only what fits. An idle Studio gives its memory back.
- Several jobs in one call run side by side, each in a fresh copy of the place.
- Nothing opens on your screen, and nothing takes your mouse, keyboard or sound. Your own Studio is left alone.

**Real tests, not guesses**
- Luau in Edit, on the server and on the client of a running game.
- `until`: waits for something to become true, no blind sleeps.
- Clicks on buttons by their words, keys, typing, hovering, phone screens, several players.
- Pictures of what the player sees, or aimed at one thing in the world.
- Frame times while something happens (`measure`), and every error of the game.

**Safe to leave alone at night**
- An agent works on a copy. Your file changes only when the whole job has passed, in one move, with the version before kept.
- Studio crashed or hung? The same job plays again in another one, up to three times.
- Did the agent's shell die before the answer came? It sends the same call again and gets the answer of the first one.
- Always 6 GB of memory stay free for you (3 GB while only one job runs).
- `publish` and code on live servers wait for your yes.

**Projects**
- Takes `.rbxl`, `.rbxlx` or a Rojo project. `pull` brings edits made in Studio back into the project's files, `diff` says what changed.

## Memory

| Same place, same test, one player | Studio with a window | kit | |
|---|---:|---:|---:|
| Empty place, running game, one picture | 2.5 GB | 1.1 GB | **55% less** |
| Real maps, 7 to 25 MB (median of 11) | 5.5 GB | 2.8 GB | **50% less** |

The first line is a test you can repeat (median of 9 runs with a window and 7 without). The second comes from kit's own log of one busy PC: 2,607 jobs of 17 chats in four days. It counts memory only that Studio uses, at its highest. On top of that an agent that is only thinking holds no Studio at all.

In those four days 2 jobs in 2,607 ended because Studio failed for good; 124 needed a second or third try, which kit did by itself. A job waited 10 seconds for its Studio (median).

## The window

[**kit-window**](https://github.com/foodcel/kit-window) shows live what your agents do in Studio, and is where you say yes to a publish. A separate install: kit does not need it, only `publish` and `cloud` do.

## Good to know

- kit uses Studio's windowless mode, which Roblox still calls early access. A Studio update can break it for a while. Then please open an issue.
- Files that such a Studio has saved are never published: Roblox warns that players may not be able to open them. kit refuses by itself.
- `publish` and `cloud` need an Open Cloud key, in the file `%LOCALAPPDATA%\kit-jobs\key`. Put it there yourself, never through a chat.
- `KIT_HOME` gives kit another folder, and so a second kit beside the first.

## Bugs and pull requests

Both are welcome, also from agents.

- **Bug?** [Open an issue](https://github.com/foodcel/kit/issues/new) with the job you sent, the answer you got, and your Studio version. `BROKEN` answers are always worth one.
- **Pull request?** Fork, change, `cargo test`, send. [AGENTS.md](AGENTS.md) says how the code is laid out and what must never happen. Small ones get in fastest.

The playtest in the real Roblox app is another tool: [rbx](https://github.com/foodcel/rbx).
