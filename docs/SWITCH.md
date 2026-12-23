# The day of the switch

What calls the tool of today (`kit`, often through the alias `STUDIO`), and what takes its place. Found by a search over this PC on 23 Dec 2026. Nothing here is done before the owner says "switch".

## Order
1. The old exe stays as `kit-old.exe`; `KIT_EXE` still points scripts to it. The old home `%LOCALAPPDATA%/kit` is left alone. The new one lives in `kit-jobs`.
2. The new exe takes the name `kit`. An old call (`kit '{"action":...}'`, `kit open`, `--steps`) is refused with one line that shows the new form. That line reaches agents whose pages are old.
3. The packs, once, before the first job: kit shows a surface's image only when it knows the texture pack Roblox made of it, and learns packs from places that name them. Four copies saved by Studio teach 139, without a Studio. In Git Bash:
   `mkdir -p "$LOCALAPPDATA/kit-jobs"; for f in c1 cw1_1 cw4_1 ea8; do kit _file quiet C:/tmp/kit-final/lab/rs/$f.rbxl C:/tmp/kit-new/out.rbxl "$LOCALAPPDATA/kit-jobs/packs.json"; done`
   Measured on 23 Dec: of the 2,405 surfaces with maps in the 16 maps of CoolPuzzleGame (`build/places`) 1,143 are known then, before that none; 1,262 stay plain (Chapter7 12 of 151, Chapter1 149 of 217), and each answer with a picture says how many. The four copies lie in a folder that is cleaned by itself: if they are gone, the result lies in `C:/tmp/kit-new/short/packs/packs.json`.
4. The pages: one page (`kit help` prints it) takes the place of the text in the skills. The skills keep only what is about Roblox, not about the tool.
5. The scripts below.
6. The old config holds `open_gate`: `todo-gate.mjs` ran before each open and refused it to an agent without a to-do list. The new tool has no open and no such gate. Ask the owner whether he wants it somewhere else (a hook of Cloudroom fits better).
7. The loop `kit eye` reads the old tool's log and would stay quiet for ever: replace it by the board, or end it.

## Scripts that call it

| Where | Calls today | New |
|---|---|---|
| agent-tools `tools/roblox-cli/env.sh` | alias `STUDIO` | `kit do`; the callers' arguments change |
| agent-tools `tools/roblox-cli/verify/night.mjs` | open, run, playtest, look, sheet, close | one `kit do` with a job per check, `shot` for pictures |
| agent-tools `tools/plans/plans.mjs`, `tools/game-lab/lib/core/kit.mjs`, `lib/cmd/rb.mjs` | `list` as JSON, to see whose Studio runs | not needed: kit's Studios stand on no screen and belong to no chat |
| agent-tools `tools/game-lab/lib/rb/studio.mjs` | play, stop | a job with `server` and `client` parts |
| agent-tools `tools/kit-check/run.sh` | `--version` | gone with the old tool |
| agent-tools `skills/roblox/code/scripts/check.sh` | build of a project | `kit do <project> '--@ save out.rbxl'` (no Studio, 0.1 s) |
| agent-tools `skills/portal-map-verify/scripts/verify-map.mjs`, CoolPuzzleGame `tools/verify-map.mjs` | steps with an instance | one job per map: `kit do maps/*.rbxl` |
| CoolPuzzleGame `tests/studio/*.mjs` | steps, runs into a game that plays | one job each; two players with `game players=2` |
| RobloxMerch `game/tools/*_shots.py`, agent-tools `ugc-item-ship/scripts/shoot.py`, `roblox/vfx/scripts/fx-strip.mjs` | pictures from a given camera | set the camera in a part, then `shot` |

## Trap
`kit.mjs` and `plans.mjs` read ANY failed answer of `list` as "no Studio runs". With the new exe they would take over a Studio of somebody else, or switch the hidden screen off under one. They change before the name does.

## Pages that teach the old commands
78 pages, 276 places in agent-tools alone (`skills/roblox/SKILL.md` and its references first). The rule `roblox-kit` on Cloudroom's Skills page is the owner's.
