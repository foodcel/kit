# The day of the switch

What calls the tool of today (`kit`, often through the alias `STUDIO`), and what takes its place. Found by a search over this PC on 23 Dec 2026. Nothing here is done before the owner says "switch".

## Order
1. The old exe stays as `kit-old.exe`, for the way back. No `KIT_EXE` may point to it: `STUDIO` in `env.sh` follows that name. The old home `%LOCALAPPDATA%/kit` is left alone. The new one lives in `kit-jobs`.
2. The new exe takes the name `kit`. An old call (`kit '{"action":...}'`, `kit open`, `--steps`) is refused with one line that shows the new form. That line reaches agents whose pages are old.
3. The packs, once, before the first job: kit shows a surface's image only when it knows the texture pack Roblox made of it. `lab/packs.json` knows 543 (23 Dec 18:00; 17 more come by 22:30 from the chat that made them with the owner's yes). In Git Bash:
   `mkdir -p "$LOCALAPPDATA/kit-jobs" && cp C:/Repos/kit/lab/packs.json "$LOCALAPPDATA/kit-jobs/packs.json"`
   Measured on 23 Dec over the 16 maps of CoolPuzzleGame as they stood at 17:12: 635 of 2,481 surfaces show no image then; with the 139 pairs of the morning it was 1,772. What stays plain are images that agents have made since noon, and each answer with a picture says how many. New images keep coming every hour: whether kit may have a pack made for each of them, once, is asked (his answer decides; nothing is built for it).
4. The pages: one page (`kit help` prints it) takes the place of the text in the skills. The skills keep only what is about Roblox, not about the tool.
5. The scripts below: two branches of agent-tools hold them ready, `kit-switch-short` and `kit-switch-pictures`. Both merge into main by themselves and touch no file that another chat has open (checked 23 Dec). They go in just before the name changes.
6. The old config holds `open_gate`: `todo-gate.mjs` ran before each open and refused it to an agent without a to-do list. The new tool has no open and no such gate. Ask the owner whether he wants it somewhere else (a hook of Cloudroom fits better).
7. The loop `kit eye` reads the old tool's log and would stay quiet for ever: replace it by the board, or end it.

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
78 pages, 276 places in agent-tools alone (`skills/roblox/SKILL.md` and its references first). The rule `roblox-kit` on Cloudroom's Skills page is the owner's.
