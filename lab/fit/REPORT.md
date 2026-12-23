# How many Studios fit, and what stops it

Every number: this PC (8 cores, 16 threads, 31 GB), Studio 0.752, our copy with the switches `fps60+norest`, the 19 MB map without its surfaces. "Busy" = others worked beside us, 90 to 98 % of the processor. A guess is called guess.

## The curve
TONIGHT 00:25: `python -I -X utf8 lab/fit/tonight.py 01:15`
By day, busy, one run each, still with the 5 s wait: 2 Studios 711 jobs an hour, 4 Studios 1,286 for the same kinds of jobs. (`fit.py 2,4 55 flags=fps60`. First told as 1,135: that sum held one kind more in the second run.)

## The walls, and what pushed them away
| Wall | Proof | What helped |
|---|---|---|
| 5 s of waiting at each open | 230 of 258 opens refused with 429; those took 5.3 s, the others 1.5 (`late.py`) | `norest`: connect 0.21 s instead of 4 to 6 (23 jobs, busy) |
| The start of a game: 4.4 to 4.8 of 6 core-s, the big map 9 to 12 | `sweep.py`, `server.py cost` | `players=0`, below |
| Uploads of texture packs held the close for 5 to 13 s | `packs.py`: 0 tries with the cleaned map, close 1.8 s | `nopbr.py`; known packs written in wait for the owner's yes |
| 240 frames in three worlds | `same.py` | `fps60`: an open place 9 % of a core, not 18 |

## The server alone (`--@ game players=0`, `RunService:Run()` in Edit)
| two runs each, busy | small place | big map |
|---|---|---|
| whole game | 5.4 core-s, 8.7 s | 11.8 core-s, 13.8 s |
| server alone | 1.2 core-s, 4.4 s | 5.4 core-s, 6.0 s |
- Honest with a guard (`server.py truth`, 55 values): it refuses a place that asks `IsClient` or uses `loadstring`; new-style server scripts are put right where old ones run, else refused. What an edit part did to a module or `_G` does not leak in.
- Still different without a word: calls only a player may make give no error, `RenderStepped` connects, network owner is nobody.
- Refused without a window: `ExecuteRunModeAsync`. No gain: ending the whole game right after the server's answer (`endtest`, `stop`): Studio finishes the start first.

## No gain
`throttle`, `noskills` on top of `norest`, `sleep0`, `nosrv` (4 jobs of each kind, busy). `nopack` does not stop the uploads.

## The rule for "one more" (`src/line.rs`)
- Memory: free memory and what Windows can still promise, whichever is less, minus 6 GB, minus what the working ones will still grow, must hold what the job needs. Learned from the last five jobs of that place, world, players, picture. One job always runs from 3 GB free.
- Processor: what OUR Studios burn, plus one more like them, stays under 90 % of all processors. Not the load of the whole PC: at 98 % four still did 81 % more than two.
- Not covered: beside programs that take every processor for hours only the memory stops us.

## What surprised me
- Studio uploads assets to the owner's account by itself when it opens a map with surfaces. Its log shows only refused tries, never those that succeed.
- In a whole game the server speaks after 1 to 2 s; most of the cost burns behind that, for a player nobody asked for.
- My own first numbers had two wrong sums and one bias; a helper told to attack them found 12 points.
