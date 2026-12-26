# The starter, and the small programs that measured

**Use these two for every try with a real Studio:** `raw.py` (starts one) and `link.py` (`Job`, `Link`, `copy`). `example.py` is a whole job in 25 lines: about 12 s, 1 GB.
```
python -I -X utf8 example.py myname
```
What the starter takes care of, so that a try hurts nobody. Never change it for a test of your own idea (`raw.py`, `Job`):
- **One start at a time** on the whole PC (a Windows lock by name), and only when every Studio younger than a minute, the owner's too, shows its sign-in in its log. All share one login that renews once (F20 to F22).
- **Only our own Studio.** `Job.empty` looks at the link's list and at the processes on its port, before and after the start, under that same lock. Both must agree twice in a row; then exactly one new empty number and one new process, ours (F250, F251). Never open a place in a Studio that was already there.
- **A desktop nobody sees,** without the right to hold the mouse (F168, F169), and a memory limit.
- **An end that always comes:** Studio ends with your script, and `Job(..., minutes=40)` ends both when the time is up, whatever hangs.
- **The link of others.** One helper owns the link's port for the whole PC (F254). Is it yours when you end, all other Studios lose their link for up to 14 s (F266). So `Link.end` waits for them, 5 minutes at most, and says so. A script that somebody kills cannot wait: never kill one while `owner()` is its helper and others have a Studio open.

When it refuses, it is right, and nothing has been opened:
| It says | Do |
|---|---|
| `not sure which is mine, so nothing is opened` | run it again: somebody else started or ended a Studio in that second |
| `a Studio has been signing in for 90 s` | look at that Studio's log; a start now could sign the whole PC out |
| `another start holds the lock since 3 minutes` | find the program that hangs in its start; end it only if it is yours |

**Memory: ask `turn.py` first, always.** `with turn(gb=2, minutes=5, who="name"):` around everything that starts a Studio. All programs of this build share that desk, so together they leave 6 GB free. `alone=True` for a run that measures time.

**Our copy of Studio with our switches:** `sys.path.insert(0,'lab/fit'); import flags; J.x=flags.exe('fps60+norest')`, before `Link(J.x)`: all worlds at 60 frames, as on Roblox's servers (else the owner's own setting counts, 240), and no 5 s wait at an open when Roblox refuses the assistant's call (F286). **Never open a map with SurfaceAppearances, only its copy from `lab/fit/nopbr.py`:** Studio makes texture packs on the owner's account by itself (252 last night), and no switch is proven to stop it (`nopack` does not). `J.window` still takes the plain copy.

**With a window** (`Job.window`): on the same hidden desktop, from our own copy of Studio's folder (made once, 1.6 GB). Its sound is off before you get it; the owner's Studio keeps its own. It takes one place in its life, so the next job needs a new one.
- `two/win_link.py window`: a whole job there, with true light, a phone's screen, play, click, key, picture. 25 s, 4 GB. `less` does the same without a window.
- `two/two_link.py`: two players, each with a click, a key and pictures. 35 s; it ends with `ALL RIGHT` or says what was wrong. It refuses while anybody has a Studio open: all such tests on a PC go through one file (F260).
- `two/win_many.py`, `two/two_less.py`, `pic.py`: three things that do not work, each asked in under a minute.

**Whose modules does an agent's code see?** `whose.py`, 20 s, 1.7 GB: through the link a fresh copy (wrong answers!), in a script made while the game runs the game's own (F270).

**Without Studio, on any PC:**
- `crash.py`: plays the rules of `DESIGN.md` part 3 (save, publish, die, send twice, go on) with a crash at every step. 25 s; it must find nothing. `crash.py teeth` leaves out one rule after the other and must find something each time (10 s).
- `freeze.py <exe> <folder>`: this one does need Studio, 45 s, 3 GB: stops Studio for 16 s in the middle of a part, as a full PC does (F346). Every job must still get its one right answer. Nothing else beside it, and no Studio of others open: a stopped Studio holds up all the others (F132). `lune run lab/clock.luau` proves the same clock without Studio, in 0.1 s. `quiet.py <exe> <folder>` is the other half, 45 s, 4.5 GB: a job that only waits for 7 s and then fails must fail once and not blame a full PC, and one long frame must not make a wait, a held key or a part's `max` longer.
- `robbed.py <exe> <empty folder>`: Studio, 70 s, 1.6 GB: does what a Roblox player does to every Studio a minute after its start, but ten times a second: deletes what the game has made at run time (F390). And looks whether our Studio leaves the folder of a stranger alone. Red: Roblox no longer knows our two switches for it.
- `late.py <exe> <folder>`: Studio again, 40 s, and the whole processor, so only while the PC is ours: a game that falls behind on a full PC, and a check in it that fails for that (F351). Right is the second try.
- `priority.py <exe> <folder>`: how much kit gets done, and how much others feel it, when foreign programs want every processor (F347). By day on 4 threads only, 6 min.
- `replace_kill.py`: what a killed replace leaves on the disk (F268). 10 s.

**Not run yet:** `owner.py` = try 8. It refuses while anybody else has a Studio or a link helper open, and today's tool has one all day. Like `two_link.py` it needs five quiet minutes from the owner.

**The other programs** made the numbers in `audit/lab.md`; each says in its first line what it asks. They expect their maps in this folder: `saved.rbxl` is here; `real7.rbxl` was the copy of a real map of 19 MB, which stays on this PC (`C:/AgentWork/kit-final/private/`; any map of that size will do). `.out` = what they said that night.
