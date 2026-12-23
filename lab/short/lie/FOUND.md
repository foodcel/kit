# Where play.rs and play.luau lie

State: 23 Dec, 12:20. One booking has run in a real Studio, on the code of `4401797`: `a1-values.luau` and `a3-game.luau`, 29 jobs with 92 parts, 0 uploads. The second booking's Studio never signed in, so nothing in it ran. What is pure Luau was then run without Studio by `offline.luau`: kit's real `play.luau` in a small stand-in for the game.

Every job has the answer I expected in its title, committed before the run.

**Shown twice?** 1, 2 and 3 were shown by two or more parts of one job. All others were seen once. Nothing has been repeated in a second booking yet.

## Seen in a real Studio

**1. A caught error in a value or a print names a wrong line, and kit's own script** (A05, A06)

    --@ server
    local _, e = pcall(function() error("boom") end) return e

- Answer: OK, `TestService.KITc712...Server:630: boom`. The client gives 633 for line 64, `debug.info(1, "l")` 638 for line 69, `debug.traceback()` 641 for line 72. In an edit part the number is right, but it reads `[string "KITa1b9..."]:77: boom`.
- True: line 61. `ended` puts only errors through `words`, never values and prints.
- Repair: put values and prints through `words`, too, without its `trim` and without the rule that `kit's own line` means Dead. That does not mend `debug.info`, which gives a bare number. If kit's half stood on one line in front of the agent's line 1, all numbers would be right by themselves.

**2. A late print lands in the next part** (A07, server and client)

    --@ server
    task.delay(0.3, function() print("late, of part 1") end) return 1
    --@ server
    task.wait(1) return 2

- Answer: `R[2]`: `late, of part 1`, then `2`.
- True: part 2 printed nothing. `said` is one list for all parts of a side.
- Repair: a list and a `print` for each part: `do local print = KIT.printer(n) KIT.F[n] = function() ... end end`.

**3. `R` is empty when the code does not write `R[`** (A08)

    --@ edit
    return 41
    --@ server
    local before = R return before[1]

- Answer: OK, `null`. `return table.unpack(R)` and `for n, v in R do` give nothing, too.
- True: 41. `keeps` in play.rs looks for the letters `R[`.
- Repair: look for `R` as a word of its own.

**4. Some values from an edit part arrive in the game as a text** (A09)

    --@ edit
    return { d = DateTime.now(), b = buffer.create(4), ray = Ray.new(Vector3.zero, Vector3.one) }
    --@ server
    return typeof(R[1].d)

- Answer: OK, `string`. The same for buffer, Ray, PhysicalProperties and Vector2int16. The other kinds arrive right.
- True: DateTime. The text in its place says that it can not travel, but only code that prints it will see that. `if R[1].d then` goes on.
- Repair: leave it nil and count it in `lost`, so that the edit part's own answer says so.

**5. `--@ game` alone is OK before the game runs** (C07)

    --@ edit
    local s = Instance.new("Script") s.Source = "error('broken at once')" s.Parent = game:GetService("ServerScriptService")
    --@ game

- Answer: OK after 0.1 s, no error listed.
- True: the script breaks at once. PAGE.md says that the game line waits until the players are in.
- Repair: when no part is left for the game, add a wait of 0 s, as `noerrors` alone does with 3 s.

**6. `players=2`, `player=2` and `size=` are ignored** (C08, C09)

    --@ game players=2
    --@ server
    return #game:GetService("Players"):GetPlayers()

- Answer: OK, `1`. `--@ client player=2` runs on the first player. `size=844x390` gives `1920, 1080`.
- True: the part is not built, and the answer does not say so. `players=0` is read by the reader and by the hub, but not by play.rs. That one is read, not run (N01).
- Repair: BAD `not built yet` for these until they are.

**7. An error of two lines loses the second one** (C02)

    --@ edit
    local s = Instance.new("Script") s.Source = "task.wait(0.5) error('Config is wrong:\\nthe price of Sword is missing')" s.Parent = game:GetService("ServerScriptService")
    --@ wait 1s

- Answer: `game error: ServerScriptService.Script:1: Config is wrong:`
- True: the reason stands in line 2. `Ear::hear` writes `Line::More` into prints.txt only.
- Repair: `More` behind an error is added to that error.

**8. `noerrors` does not see what breaks when the game closes** (C03)

    --@ edit
    local s = Instance.new("Script") s.Source = "game:BindToClose(function() error('the save failed') end)" s.Parent = game:GetService("ServerScriptService")
    --@ noerrors

- Answer: OK. PAGE.md says `at any time`.
- Repair: PAGE.md says `until the last part is over`. Or kit stops the game first and then looks.

**9. `return ""` looks like no value at all** (A01)

- Answer: no line for that part. `return "null"` and `return nil` look the same, too.
- Repair: show `""` when the only value is an empty text.

**10. A game that hooks every RemoteFunction ends as Dead** (C15)

    --@ client max=2s
    for _, r in game:GetDescendants() do if r:IsA("RemoteFunction") then r.OnClientInvoke = function() return "hooked" end end end return 1
    --@ client max=2s
    return 2

- Answer: DEAD, `the game has not said a word more`, after 23 s. The hub would play it three times and say BROKEN: Studio failed.
- True: the job took kit's wire. I read this from the code: `say` gets nil as its text and breaks. DESIGN.md already leaves jobs that imitate kit.
- Repair, if wanted: an answer that is no text is a FAIL: `the game answers in place of the player's side`.

**No lie, but it costs a minute** (C12, C13): the job after `game:GetService("Players"):ClearAllChildren()` was ready only after 62 s. `stop` waits its full 60 s; probably Studio takes no stop without a player (compare F292). Repair: after 5 s go on to `close`.

**The account's name gets into answers.** A game error of a LocalScript reads `Players.<account>.PlayerScripts.Hud:1: ...`, and so does the reason of a FAIL. `input.luau` already leaves that name out. Rule 9 keeps it out of git, but agents paste answers.

## Seen without Studio, in kit's real play.luau

`lune run lab/short/lie/offline.luau`. What play.luau says is shown. That play.rs then calls it Dead is read from its code (an error on `kit's own line`, or silence). The jobs for Studio are in `a4-dead.luau`, `a4b-dead.luau` and `g1.luau` from `gen.py`.

**11. `error` with a level is called kit's own fault** (D01, D02, D03)

    --@ server
    error("no laser", 2)

- play.luau says: `KIT'S OWN LINE 427: no laser`, first frame `line 2`. So: Dead, three times, BROKEN.
- True: FAIL, `no laser`. Level 2 at the top of a part points at who called the part, and that is kit. A helper with level 3 does the same.
- Repair: the first frame of the trace decides whose error it is, not the text.

**12. A forgotten `local` breaks kit** (D04, D05, D08, D05b)

    --@ server
    type = "Fire" return type

- play.luau says: a FAIL with `error in error handling`, and no line. After `table = workspace` or `os = "windows"` kit's script itself breaks off: silence, Dead.
- The worst is `next`: after `next = workspace` in part 1, `return { 2 }` in part 2 came back as OK `[2,"Name":"Workspace"]`. In a real Studio that needs a table in `next`, not a thing of the map.
- True: legal Luau that harms only the agent's own code. Kit's half and his code share their globals.
- Repair: one line at the top of kit's half: `local table, type, typeof, next, os, task, string, ... = table, type, typeof, next, os, task, string, ...`. An edit part is not hit (D07), and `string` did no harm (D06).

**13. `...` in a server or client part** (D09, D10)

    --@ server
    local first = ... return first

- The spelling check passes, but the planted script does not compile: `Cannot use '...' outside of a vararg function`. Server: silence, Dead. Client: by the code, a FAIL that says `does its code run for ever`, and that Studio is ended.
- True: null.
- Repair: `KIT.F[n] = function(...)`.

**14. 199 or 200 locals in an edit part** (G01), and `...` there (D11)

- 199 locals pass the check, then: `KIT'S OWN LINE 498: attempt to call a nil value`. Dead. `select("#", ...)` gives 2, not 0.
- True: a chunk may have 200 locals. `local R, print = ...` takes two of them.
- Repair for both: `local R, print = ... return function(...)`, his code, `end`.

**15. A long list from edit to the game becomes a sentence** (D20)

    --@ edit
    local t = {} for i = 1, 5000 do t[i] = i end return t
    --@ server
    return #R[1]

- Planted: `KIT.R[1]="R[1] is too big to go from edit into the game: 298905 letters"`. So the answer would be OK with the length of that sentence.
- True: 5000. Each number costs an attribute and 60 letters of code.
- Repair: write numbers, true and false as they are. What still does not fit is a FAIL of the edit part, not a value.

**16. A zero byte and a backslash with a zero look the same** (N04): `{ "a\0b", "a\\0b" }` gives `["a\\0b","a\\0b"]`. Small. Repair: let `JSONEncode` write the zero.

## Not sure

- An error that is a table with `__tostring` shows as `{"code":7}`, not as its text `shop is closed` (A04). I have not looked at what Studio itself prints for it.
- The game sees three things of kit in TestService, where without kit it sees none (C17).
- A character that is destroyed at once was still there for the client part (C13). My attack may have been too slow.

## Right in this booking

Numbers, control signs, spaces at the edges of our 800 letters, paths and addresses in values; metatables that throw, tables inside themselves; error with nil, a table, no line, two lines; 300 parts from edit to both sides; TestService's red line, a broken LocalScript and a spelling mistake under `noerrors`; words that only look like errors; frame times; a player who throws himself out; `Players:ClearAllChildren()`; 4,000 events and 4,000 calls at once; new names for kit's script and for TestService.

## Still to run

Each line is one booking, from the root of the repo, with `KIT_HOME=C:\tmp\kit-new\lie\home`. First: `python -I -X utf8 lab/short/lie/gen.py C:/tmp/kit-new/lie/gen`.

    python -I -u -X utf8 lab/short/real.py play::real small lab/short/lie/a4-dead.luau
    python -I -u -X utf8 lab/short/real.py play::real small lab/short/lie/a4b-dead.luau lab/short/lie/a6-new.luau C:/tmp/kit-new/lie/gen/g1.luau C:/tmp/kit-new/lie/gen/g4.luau
    python -I -u -X utf8 lab/short/real.py play::real small lab/short/lie/a2-time.luau lab/short/lie/a5-save.luau C:/tmp/kit-new/lie/gen/g2.luau C:/tmp/kit-new/lie/gen/g3.luau C:/tmp/kit-new/lie/gen/g5.luau
    python -I -u -X utf8 lab/short/real.py play::real C:/tmp/kit-new/lie/deferred.rbxl lab/short/lie/b1-repaired.luau

`deferred.rbxl` is `lab/saved.rbxl` with `SignalBehavior = Deferred` and `StreamingEnabled`. That kind of map, the saved files, the time limits and all spots repaired on 23 Dec are not attacked in a real Studio yet.

Not tried on purpose: `settings()` in an edit part. It belongs to the whole Studio (DESIGN.md names `QualityLevel`), and it might write into the owner's own settings.
