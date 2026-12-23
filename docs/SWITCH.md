# The day of the switch

What calls the tool of today (`kit`, often through the alias `STUDIO`), and what takes its place. Found by a search over this PC on 23 Dec 2026. Nothing here is done before the owner says "switch".

## Order
One command does steps 1 to 5, in about a minute: `bash C:/tmp/kit-new/switch/switch.sh` says whether all of it fits now and changes nothing, `switch.sh go` does it and makes one picture as a try, `switch.sh back` takes it back; what others wrote into a page since then stays. Rehearsed on 23 Dec on a full copy of agent-tools with all its open changes: go, back, every page compared byte for byte. No Studio of the old tool may be open, so the best moment is 00:00, while the other chats are paused.

1. The old exe, its plugin for the owner's own Studio (`Kit.rbxm`) and the pages as they are go to `C:/AgentWork/kit-old`. No `KIT_EXE` may point there: `STUDIO` in `env.sh` follows that name. The old home `%LOCALAPPDATA%/kit` is left alone. The new one lives in `kit-jobs`.
2. The scripts below: the branches `kit-switch-short` and `kit-switch-pictures` of agent-tools are merged. They touch no file that another chat has open.
3. The new exe takes the name `kit`. An old call (`kit '{"action":...}'`, `kit open`, `--steps`) is refused with one line that shows the new form. That line reaches agents whose pages are old.
4. The packs, once: kit shows a surface's image only when it knows the texture pack Roblox made of it. `lab/packs.json` knows 560: all of the maps' images but the newest (23 Dec 18:20; 414 of them made that day, with the owner's yes). Measured over the 16 maps of CoolPuzzleGame as they stood at 17:12: 587 of 2,481 surfaces show no image then; with the 139 pairs of the morning it was 1,772. What stays plain are 97 images that agents have made since noon, and each answer with a picture says how many. New images keep coming every hour: whether kit may have a pack made for each of them, once, is asked (his answer decides; nothing is built for it).
5. The pages: one page (`kit help` prints it) takes the place of the text in the skills; they keep only what is about Roblox. 76 pages change, 4 go. About 90 pages of agent-tools hold changes of other chats that nobody has committed: `pages.sh` merges into them line by line and commits nothing. The branch `kit-switch-pages` holds those unfinished pages: it is never pushed, and stays until this step is done.

By hand, after that:

6. Commit the pages that were clean before, push agent-tools.
7. The old config holds `open_gate`: `todo-gate.mjs` ran before each open and refused it to an agent without a to-do list. The new tool has no open and no such gate. Ask the owner whether he wants it somewhere else (a hook of Cloudroom fits better).
8. The loop `kit eye` reads the old tool's log and would stay quiet for ever: replace it by the board, or end it.
9. The board: `npm ci` in `board/`, then `room-cli plugin install C:/Repos/kit/board`. It needs the owner's click.

## Scripts that call it

| Where | Called | Now, on the branch |
|---|---|---|
| `tools/roblox-cli/env.sh` | alias `STUDIO` | stays plain `kit`: an old call gets kit's own line "it is a new tool" with the new form |
| `tools/roblox-cli/verify/` | a queue of checks for the night | gone: an agent asks kit at once. Two checks that waited in it since 26 Nov ran as plain `kit do`, both fail for real: a script-built R15 rig has 15 AnimationConstraints, not Motor6Ds; the picture of a flipbook must be 1024 x 1024 |
| `tools/plans/plans.mjs`, `tools/game-lab/lib/core/kit.mjs`, `lib/cmd/rb.mjs` | `list` as JSON, to see whose Studio runs | gone, and with it the trap that any failed answer meant "no Studio runs". game-lab knows a Studio by its folder |
| `skills/roblox/code/scripts/check.sh` | build of a project | calls `rojo build` itself, needs no kit |
| `tools/kit-check/run.sh` | tests of the old tool | they are out |
| `skills/portal-map-verify`, `ugc-item-ship/scripts/shoot.py`, `roblox/vfx/scripts/fx-strip.mjs` | steps with an instance, pictures from a given camera | jobs of the new kit; the map check lives in the game's own repo |

Not tried: game-lab opening a Studio of its own (that is a window on the owner's screen).
Left for the day itself: the word `NIGHT` out of the pages and of `skill-lint` in one go; `tools/kit`, the old source, goes; the 124 check files of the roblox skill (`*/scripts/studio-checks/*.luau`) run as they are, because a returned `{ ok = false }` fails a job.

## Pages that teach the old commands
- agent-tools: step 5. The rule `roblox-kit` on Cloudroom's Skills page is the owner's.
- The games' own repos: `C:/tmp/kit-new/switch/others.md` lists 20 places, line by line, with the new text. Two scripts must change before their pages can: `tests/studio/bot.mjs` of CoolPuzzleGame (it writes steps of the old tool) and the replay of parity-lab (it calls a `studio.ts` that is gone already). To the chat of each game, on the day itself.
- MW2 starts Studios through a lock of its own (`studiolock.ps1`, `run-in-roblox`): kit does not know them. Ask the owner whether these move to kit, too.
