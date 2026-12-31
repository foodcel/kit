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
- kit remembers what memory each place took, and starts only what fits. An idle Studio gives its memory back and hardly touches the processor.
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

## Trust me bro benchmarks (test it yourself)

**One Studio in kit takes about 1.2 GB of memory, and a quarter of a core while the game runs.** With a window it is 2.5 GB and 0.8 of a core.

**The same job, three ways** (change a small game, play it, open a door, take a picture):

| One agent | Normal Studio | Roblox's headless Studio | kit | kit, second job |
|---|---:|---:|---:|---:|
| Memory | 2.5 GB | 1.2 GB | 1.2 GB | 1.3 GB |
| Processor time | 32.5 s | 9.8 s | 9.8 s | **4.4 s** |
| Time | 11.8 s | 10.2 s | 9.3 s | **3.7 s** |

The savings of a single game come from Roblox's own headless mode, which kit runs on. kit adds the rest: a queue for all agents, Studios that are used again, a second try when Studio fails, and your file changes only if the job passes.

**One AI agent, one real task** (build a door button, prove it with a mouse click; the same model, three runs each, all nine passed a hidden test):

| | Normal Studio | Headless Studio | kit |
|---|---:|---:|---:|
| Time | 122 s | 94 s | **44 s** |
| Calls | 13 | 13 | **4** |
| Tokens read | 379,000 | 375,000 | **112,000** |

**Ten agents at once**, one job each:

| | Normal Studio | Headless Studio | kit | kit, Studios warm |
|---|---:|---:|---:|---:|
| All ten done | 72 s | 44 s | 24 s | **13 s** |
| Processor time | 348 s | 99 s | 83 s | **69 s** |
| Memory, all Studios together | 6.4 GB | **2.4 GB** | 4.4 GB | 6.2 GB |

**Got memory to spare? kit uses it.** One Studio is about 1.2 GB. When agents wait and memory is free, kit opens more of them and keeps them ready: up to 6 here, about 6 GB in use together (Windows counts up to 11 GB as reserved). That buys the speed: ten jobs in 13 s instead of 44, for less processor. kit opens no further Studio when that would leave less than 6 GB free for the rest of your PC, and one that nobody needs closes after 10 minutes. Is every bit of memory precious to you? Then plain headless Studios need the least.

**The running game, idle Studios and real maps:**

| One player | Studio with a window | kit | |
|---|---:|---:|---:|
| Processor, game running | 0.78 of a core | 0.23 of a core | **71% less** |
| Processor, whole 20-second test | 23.8 core-seconds | 8.5 core-seconds | **64% less** |
| Processor, Studio open and idle | 0.4 to 0.6 of a core | 0.05 to 0.09 of a core | **about 85% less** |
| Memory, real maps of 7 to 25 MB | 5.5 GB | 2.8 GB | **50% less** |

An agent that is only thinking holds no Studio at all.

**Test it yourself:** [`lab/bench`](lab/bench) has the scripts (Python with `psutil`; the window run copies Studio once, 1.6 GB). Close every Studio, then:

```
python lab/bench/many.py headless a 10
python lab/bench/many.py window a 10
python lab/bench/many.py kit a 10
```

<details><summary>How it was measured</summary>

On a PC with 8 cores and 32 GB. Processor time is one core at full work: two busy cores for 5 seconds are 10 s.

- **The same job, and ten agents:** `examples/Town.rbxl`, medians of 3 runs, 6 with ten agents and warm Studios (kit's memory with one agent: one run, and two warm). Memory is what the Studios alone really use, at its highest. Studios start one after the other, because they share one login; kit does the same. The other two got a queue from us that also leaves 6 GB free: Studio has none of its own. In one of the 6 warm runs a Studio got stuck while closing, and its job came 30 s later in another one. All this with 12 to 14 GB free at the start. Three first rounds of kit that began with only 7 to 11 GB free are not in the table: they took 34 to 51 s, and in one of them two of ten jobs were still waiting after 50 s.
- **One AI agent:** Claude Sonnet, medians of three. The other two used Studio's own MCP server through a small command, one agent at a time. Tokens read: all that the model read over all its turns, most of it from the cache.
- **One player, processor:** the first example place, the same test four times each way (the window was 1280 x 720), the median, without the start of Studio. Big maps were not compared. The idle line comes from earlier measurements.
- **Memory of real maps:** the median of 11 maps in kit's own log of one busy PC, 2,607 jobs of 17 chats in four days. 2 of those jobs ended because Studio failed for good; 124 needed a second or third try, which kit did by itself. A job waited 10 seconds for its Studio (median).

</details>

## The window

[**kit & rbx interface**](https://github.com/foodcel/kit-rbx-interface) shows live what your agents do in Studio, and is where you say yes to a publish. A separate install: kit does not need it, only `publish` and `cloud` do.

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

## Licence

**Free to use, change and share, not to sell.** [MIT with the Commons Clause](LICENSE): fork it and do what you like, but nobody may sell kit, or a product or service that is mostly kit. Games you make or test with it are yours to sell. With a pull request you allow foodcel to use, license and sell your change as part of kit.
