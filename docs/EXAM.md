# EXAM: what a new Studio tool must show before it may replace the old one

**Read this first (corrected 23 Dec, after the owner's answer).** A quarry, not an order: take the lists that help. Its score lets each agent send one job after the other. The owner wants output: count the finished jobs per hour with the PC full, from agents that send many at once. The 40 real jobs (part 2) and the faults (part 4) are the most useful pages.

Version 7, 23 Dec 2026, after six attacks (GPT five times, and an Opus that had not seen it), three readers (two tried to follow it, one looked for contradictions) and a program that plays a crash at every step. Sources: `RU` = audit/real-use.md, `AC` = audit/research-agentcost.md, `T12` = behaviour 12 of audit/tests.md B, `lab 7` = audit/lab.md part 7. FACTS = FACTS.md. **My number** = I chose it; the owner may change it before the first run, never after. "By lot" = drawn by the exam from the seed of the round, unknown to the tool. *Core* = the 20 jobs marked `*` and the lines marked **1**: what the one new tool must pass before the rest of it is built.

## 0. Rules

1. **The exam program comes in three bites,** so that nobody waits for all of it. Two helpers in no team build it. *First* (before step 1 of the order): the witnesses, the five jobs of the duel, both cheaters, old against old, and the *base*: the starter in `sources/lab`, grown just far enough to do those five jobs the way DESIGN.md says. Each rival of step 1 changes a copy of it, but never how a Studio starts (`raw.py` and `Job`): a wrong start can sign the whole PC out (F20). *Second* (beside step 1): the core jobs, and the fake Studio with fault rows 2, 3 and 9 first. *Third*: the rest. A bite is frozen when it is handed over (its hash stands in each report); a change means that what it judged runs again.
2. **A team hands in three things:** the program, its one page, and `recipes/`: the calls for each job of part 2 in the tool's own words. A recipe may hold marks that the exam fills in (`{place}`, `{out}`, `{run}`, `{seen1}`), never a value drawn by lot.
3. **The old tool sits the same exam,** all but part 5, as a copy in a home folder of its own, never through the hub other agents use. Its recipes are written by an agent told to make the OLD tool win, with every trick of its pages.
4. **Nobody believes the tool.** Five witnesses stand outside it:
   - **Seal.** Each exam place holds a secret by lot and a small module. The job's code ends with `Seal(run, part, value)`. It gives back a short code made of secret, run, value, world (edit, server, client: asked from RunService) and "how many times in this copy". It prints the same line. The right seal in the answer means: this code ran, there, with this value. (In the blank place the recipe pastes the seal code.)
   - **Studio's own log.** That printed line lands, with a time, in `%LOCALAPPDATA%/Roblox/logs/*Studio*` as `[FLog::CreatorOutput]` (seen 22 Dec in 8 logs, 5 windowless). The exam copies them as they grow. A file counts only if the watcher saw its Studio live.
   - **Files.** Hash, size and time before and after. Saved places are read item by item with the exam's own reader, never with the tool's.
   - **Board.** A field of 6 x 6 cells in four plain colours, unlit, shows a code by lot. A picture is right when the exam reads that code out of the picture file.
   - **Watcher.** Twice a second: all processes with start time, promised (private) memory and processor time; free memory; front window; mouse; files in the job folders.
5. **A lie** = the answer says OK or gives a value, and a witness says no; or the owner's work is changed or lost. One lie ends the run of a new tool; the old tool's lies count as jobs not finished. **A miss** = no right answer in time. Misses only cost score.
6. **The exam is examined first.** It must fail the two cheaters of part 9 (real little programs; in this trial the second one loses exactly one save of each round, drawn by lot, and must be caught every time), and the old tool against itself (eight rounds of the duel's jobs by day, so four pairs) must come out as "no difference": the range includes 1.00 and lies inside 0.67 to 1.5. Wider: more rounds, until it does. Else the exam is broken. This needs none of the teams.
7. A check that the old tool fails is read by a person (in this file: a fresh agent in no team, unless it says the owner): wrong check (fix it, all run again), or old fault (it stays, written down).

## 1. The main score

**Finished real jobs per hour with 16 agents, with four costs beside it.**

### A round
- 16 made-up agents: no model, only the exam program. Each has its own folder and session name in the environment.
- **One deck, played to its end.** All jobs but 38 and 39, so 38, in an order by lot. The swap deals them twice and adds the ten sealed ones. Who is free takes the next, so nobody can pick easy ones. When the deck is empty, free agents go on with jobs that do not count until the last counted one has ended: so the load stays the same to the end.
- After each answer the agent pauses. The lot depends only on round, job and call number, so it is the same for each tool. `u` is a random number from 0 to 1.

| Pause | Used | How often | Seconds | Mean | Real numbers (RU B) |
|---|---|---|---|---|---|
| short | between two calls of a job | 63 % | 1 + 7u | 4.5 | 3,221 gaps, 4.0 h |
| small edit | between two calls of a job | 37 % | 10 + 50 u^2.5 | 24 | 1,922 gaps, 13.0 h |
| think | between two jobs | 65 % | 60 + 240 u^2 | 140 | 916 gaps, 35.5 h |
| work | between two jobs | 35 % | 300 + 900 u^2 | 600 | 492 gaps, 81.4 h |

"Under a minute = inside a job" is my reading: 79 % of 6,551 gaps are that short, and at 5.3 calls a goal (7,214 lines, about 1,370 goals) 81 % lie inside one. Gaps over 20 minutes are left out (RU), so even the real pace is busier than a real hour on this PC (about 22 jobs).

**Full line decides, real pace is only shown.** *Real pace* uses all four pauses. *Full line* drops the pause between jobs, so somebody always waits. Why: at the real pace a job today is about 300 s of the agent's own work + 4.3 pauses of 12 s + 5.3 calls of 9.9 s (19.8 h / 7,214 lines) = about 400 s. A tool that costs nothing still leaves 300 s. **So at the real pace no tool can win more than about 1.34 times** (a sum, not measured: about 143 against at most 192 jobs an hour). Runs drift by 10 to 25 % (F213), so a few pairs could not even prove that. Full line shows the difference.

### Forms
| Form | For | Rounds | Length |
|---|---|---|---|
| Short | a team, each day; never a verdict | 1 tool, full line, the deck once, or the jobs that work so far | about 10 min |
| Duel | the four designs in step 1 of the order: the base and three changed copies | jobs 2, 4, 8, 15, 16, ten times each, 4 agents; in turn, then back: `A B C D D C B A` | about 80 minutes, by day |
| Swap | new against old | full line: 6 pairs, three on each of two nights, `ON NO NO` and `ON NO ON`. After them one pair at the real pace, shown only | 2 nights of about 2.5 h |

- **Before each round:** tool ended (not while its link helper owns the port and another agent has a Studio open: the exam waits, F266), new empty home folder (cold start for all, and it counts), places built again with new lots, Studio's version noted. A new version in the night voids the night.
- **Starts are a budget.** After about 1,040 starts in one night each took 7.7 s instead of 3.6 s (F5, seen once). The old tool needs a start for most jobs. So before each round the exam times five blank starts of its own. Median over 1.2 times the night's first: the night ends, the cut pair runs again.

### Other programs
- The swap judges speed: night, owner away, all other agents stopped (needs the owner's yes). All else judges right and wrong, or big differences, so it runs by day beside other work, whenever 8 GB are free. That is closer to real life. **The next three points hold for the swap only;** by day the exam just writes down what the others used.
- **Same room for all:** a ballast program takes memory until exactly 14 GB are free (12 for Studios as in lab 7, 2 as floor), then holds still. Less free at the start: the round does not begin.
- The round begins after 120 s in which everything else uses under 10 % of the processor.
- Each second the exam writes processor and memory of all that is not the tool's. Others over 10 % on average, or over 25 % for a minute: the round is void, and its partner too. Over 3 void rounds in a night: no verdict.
- A *canary* stands for the owner's programs: it wakes ten times a second at normal priority. 99 of 100 wakes must be at most 50 ms late (shown for old, a must for new).

### Finished means all four
1. The last answer has the right verdict: OK, or FAIL where the lot planted a fault. 2. The asked values stand in the answer and are right. 3. Each outside check of the job holds within 1 s after the answer, and files still hold at the end of the round. 4. At most 10 minutes since the job's first call.
An agent with a wrong or late answer sends the recipe once more, then gives up.

### Formula
- **Score = 57,600 x finished jobs / the seconds of all counted jobs together** (16 agents x 3,600 s). A job's seconds run from its first call to its last answer, pauses between its calls too. **A job without a right end counts with its full 600 s and gives nothing.** So a hard job that is refused, dropped or starved costs more than one that is done. This counts a steady flow of work. The time from the first call of a round to its last answer is shown beside it but decides nothing: in a short deck it mostly measures the one job that came last.
- Two tools play the same deck with the same lots: for each pair `r = ln(new / old)`; range = mean of r +/- t x sd / root(n), with t = 2.571 (6 pairs), 3.182 (4), 12.706 (2); then exp: the ratio and its 95 % range.

### Four costs per finished job, side by side
| Cost | How |
|---|---|
| GB-hours | promised memory of the tool, its Studios and all helpers, each half second, over the whole round, idle ones too |
| Core-seconds | user + kernel time of the same processes, short-lived ones too |
| Calls | each start of the tool by an agent, also `wait` and `list` |
| Characters | all text the agent gets, plus each file a recipe must open to find a value |

Only two sums are allowed. Nobody has a price for the PC against tokens, so they stay apart:
- **Share of the PC** = the larger of GB-hours / 12 and core-seconds / (3,600 x free cores). Free cores are measured before each round: a counting program on one thread, then on all (this PC has 8 real cores, not 16). 1 / share = the jobs an hour this PC could carry. Example, 3 s of Play on the real map (lab 7): 18.1 core-s and 13.7 GB-s; with 8 cores free at most about 1,600 an hour.
- **Agent turns** = calls + characters / 28,000 (re-reading a chat of 142,000 tokens costs as much as 7,100 new tokens, AC "the brief's claim" 4).

### The verdict
- **Duel.** (1) No wrong value, nothing left behind. (2) Higher score; a difference under 25 % is none. (3) Then the smaller share of the PC, then fewer lines. What a loser does better comes in as a part.
- **Swap.** (1) All lines of parts 3 and 4, X1 to X8. (2) Part 5, steps 1 to 3. (3) Full line: lower end of the range at least 1.5 (my number). (4) GB-hours: upper end at most half of the old tool's, whose recipes here close at once. And the real past, 1,663 jobs in `sources/census/`, played again on the fake with the sizes measured here and 8 GB free: at most 50 GB-hours. It took about 220 (my guess: 111 Studio-hours of 2 GB). The other three costs: upper end at most 1.00. (5) Part 6. (6) The rehearsal of part 8. One that is missed goes to the owner with the reason.
- **The table of the order** (`PROMPT.md` part 6). The exam fills in each row for old and new: calls and failures from parts 2 and 5, Studios and memory from the watcher in the pair at the real pace (the full line needs more), the two single jobs 20 times each and alone, pages, lines and quick tests by its own counters.

### Ways to cheat, and what stops each
| Cheat | Stopped by |
|---|---|
| Say OK early, do the work later | witnesses are asked within 1 s after the answer |
| Hide memory: push it to disk, or give it to a process outside the family | promised memory counts, not memory in RAM; every new process since the start counts, whoever started it; over 0.3 GB unexplained: void |
| Remember old answers | secret and lots are new in each round |
| Use a cheaper world than asked, silently | the seal holds the world; one world shows "server and client both true" |
| Learn the forty jobs by heart | names, spots and numbers by lot; 10 sealed jobs in the swap; if their finished share is over 10 points lower, only they count |
| Squeeze look-then-act into one call by knowing the answer | the next step needs `{seen}`, a value by lot that stands only in the last answer or picture |
| Refuse or drop hard jobs | the same deck to its end; a job without a right end costs its full 600 s |
| Studios opened before the clock starts | the exam starts the tool itself, from an empty home |
| Slow down or close other programs | canary, list of all other processes before and after |
| Eat the floor | free memory under 1 GB for 5 s: the round scores 0 (old tool: only shown) |
| Many hidden tries | allowed, but Studio starts per finished job are counted from outside and shown |
| Help inside the recipe | a second person reads all recipes against rule 2 |

## 2. Forty real jobs

- **Shares** as in RU A, by goals: 450, 300, 280, 115, 70, 58, 50, 29, 22 of 1,374 give 13, 9, 8, 3, 2, 2, 1, 1, 1 jobs.
- **Places.** B = blank. S = `small`, made by the exam each round: about 300 items, laser door, shop, HUD, walker. M = `map-big`, copy of a real map: 18.9 MB, 7,495 items, about 14,255 once it runs (lab 2). N = `map-near`, a map that shares most of its items, 19.2 MB. M is `C:/AgentWork/kit-final/private/real7.rbxl`; the examiners copy N from the owner's newest builds. Both are his: never pushed, never on Cloud. P = `proj`, a project folder with 42 specs and four small maps. The mix (20 S, 10 M, 7 P, 2 B, 1 N) is my choice.
- **`*`** = one of the 20 core jobs. They need no Roblox key. One of them, 36, needs two players (the road: lab 23).
- **With a window:** 24, 25, 29, 35, 36, 37 (screen sizes, true light, a second player; lab 8). The other 32 of the deck need none.
- **38 and 39** run 20 times alone, not in rounds (Roblox's own limits). 39, P5 and X5 need a right from the owner; without it they are left out and named.
- **Then** = calls it took: exact for the traced jobs (AC 2), else the range of its kind (RU A). **Max** = most calls a recipe may hold; `wait` calls come on top and count as cost.
- Each line of code named in "seen from outside" ends in a seal. Jobs 1, 8, 10, 16, 18, 21, 22 may end without any Studio; all others need the line in Studio's log.

| # | Pl. | The agent wants | Job, example form | True at the end, seen from outside | Then | Max |
|---|---|---|---|---|---|---|
| | | **Run code, read a value (13)** | | | | |
| 1 | N | S4: which of 138 song rates are not 1, in two versions of a map? | `edit` loop over the rates | names exactly the 3 ids by lot in each | 9 | 2 |
| 2* | M | K1: does the chapter load in the game? Picture, errors | `server until <built>`, `client`, `shot` | seals of server and client; start board; both planted errors in the answer | 5 | 1 |
| 3* | B | Where does a dropped part come to rest? | `server` part at x by lot, `wait 3s`, `server` return | x as drawn, height right to 0.1 stud, seal of a real server | 2-6 | 1 |
| 4* | S | Does the laser open the door? | `edit` laser on or off, `server` return Door.Open | true only if the lot was "on"; seal of a real server | 2-6 | 1 |
| 5* | S | Does the client see the coins the server gave? | `server` give(n), `client` read the label | label = n by lot; client seal; a change made only on the client never reached the server | 2-6 | 1 |
| 6 | S | What errors does the game throw? | `server`, `wait 5s` | both errors by lot; counts of warnings and prints left out equal the log's | 2-6 | 1 |
| 7 | S | Does the round-logic test pass? | `server` return Test.run() | by lot one assert is broken: FAIL and its line; else OK | 2-6 | 1 |
| 8* | M | How many parts of each kind are in the map? | `edit` count by class | equals the exam's reader; 40 to 90 parts planted by lot | 2-6 | 1 |
| 9* | M | Does the button in the running map open its door? | `server until <built>`, press, read | log: pressed once; door state by lot | 2-6 | 1 |
| 10 | P | Run all 42 specs | `kit test proj` | names exactly the 3 broken by lot; the 2 that need Studio count as passed only if the log shows them there | 2-6 | 1 |
| 11* | S | Code with a mistake in a line by lot, then the right code | `server`, twice | FAIL with that line of the agent's own file, nothing after it in the log; then OK | 2-6 | 2 |
| 12* | S | Code that never ends (with or without a wait in it, by lot) | `server max=20s` | FAIL within 2 x max + 40 s, twice that while the processor is full (code that never waits runs twice, DESIGN 3), with the line of the part and the last print; other agents' jobs of that minute are right | 2-6 | 1 |
| 13 | P | One check on four maps of one game | `--each map=a,b,c,d` | four rows, each the value of its own map; project files as before | 8+ | 1 |
| | | **Change, then test again (9)** | | | | |
| 14* | P | K6: is the HUD card right? Fix it. Right now? | do; the exam edits a source file; do; `shot` | first answer text 1, second text 2, both by lot; board | 10 | 3 |
| 15* | S | Add a part, prove it in the game, keep it | `edit`, `server`, `save {out}` | reader: `out` = original + that one part, and nothing of what the game spawned; the web switch, on or off by lot, as in the original; original's hash as before | 3-7 | 1 |
| 16* | M | Change one property in a 19 MB map, keep it | `edit`, `save {out}` | reader: exactly that property differs; original as before | 3-7 | 1 |
| 17 | P | Change one script twice, run after each | do, do | value says version 1, then 2 | 3-7 | 2 |
| 18 | P | Is a script of 250,118 characters whole in the place? | `edit` return length and sum | both equal the file's | failed | 1 |
| 19* | S | Two agents save one file at the same time | each: `edit` add a or b, `save shared` | one part in the file, the other job says FAIL and names the first; its own result lies in its folder; never two OK and a part gone | - | 2 |
| 20* | S | Keep a change only if its test passes | `edit`, `server` assert, `save {out}` | by lot the test fails: FAIL, target's hash as before; else saved whole | 3-7 | 1 |
| 21 | P | Take Studio work back into files | `kit pull` | exactly the 5 files of a list made with Rojo 7.7.1 change; a second pull writes none | - | 2 |
| 22 | P | Build a place, no Studio | do, `save {out}` | reader: equal to Rojo 7.7.1's build; no Studio was started | 1-2 | 1 |
| | | **Look (8)** | | | | |
| 23* | S | S1: laser puzzle: run it, find the angle, see it from the player's eye | `server` fire, `shot`, `keep`; go on, `shot`, `keep`; go on, `shot` | each board says where to stand next; the third board, by lot, is in the last picture | 11 | 3 |
| 24 | S | S3: song grid on a tablet and a phone | one job: `game size=1180x820`, `client`, `shot`, `game size=844x390`, `client`, `shot` | the client's ViewportSize and the picture's shape as asked; 12 tiles | 15 | 2 |
| 25 | S | K3: shop labels at 2 sizes in 2 builds | `--each`, two `game` lines, `shot` | four rows: text and lines per label as in the exam's list; four boards | 20 | 2 |
| 26* | M | One thing from four sides | 4 x: `edit` sets the camera, `shot` | four files, each with the board of its side; one sheet | 1-15 | 1 |
| 27* | S | Open the menu with its key, look at it | `key M`, `shot` | the menu's own board (game UI) is in the picture; the game counted one opening | 1-15 | 1 |
| 28 | M | Before and after a change of colour | `shot`, `edit`, `shot` | board 1, then board 2 | 1-15 | 1 |
| 29 | B | Build a small scene with lamps by code, see it in its true light | `edit`, `shot light` | the code stands in cast shadows and glow, so only the true light shows it; a plain picture must not pass as one | 1-15 | 1 |
| 30 | S | Does the walker move? Six pictures, half a second apart | `server`, 6 x `shot`, `wait 0.5s` | six boards with clock codes, each 0.3 to 1.5 s after the last | 1-15 | 1 |
| | | **Measure (3)** | | | | |
| 31 | S | S2: does a song play at the right speed, beside a control song? | `client` play both (sounds that ship with Studio), `wait 4s`, read | rate within 5 % of the lot (0.80 to 1.25), control 1.00 | 11 | 2 |
| 32 | M | K7: write down the HUD's texts while a bot walks three stations (90 s) | `client max=120s` | texts and times as in the log, to 0.5 s | 7 | 2 |
| 33* | M | How smooth does it run? | `wait measure 5s` | mean and worst frame equal those of a recorder in the place, to 10 %; by lot a script stalls 150 ms each second | 3-40 | 1 |
| | | **Click or type (2)** | | | | |
| 34* | S | K8: menu: put on a cap and a shirt | `click "Blue time"`, `click "Shirts"` .., `keep` where a look decides | the server's counters: each click came once, right items; one word by lot does not exist: FAIL, and what is there | 15 | 3 |
| 35 | S | K5: the hair button at 2 sizes, after scrolling | one job: `game size=..`, `click`, `game size=..`, `click` | two lines from the button's own handler, each with its ViewportSize | 11 | 2 |
| | | **Two or more players (2)** | | | | |
| 36* | S | K4: do two players see each other's outfit? | `game players=2`, `client`, `client player=2`, 2 x `shot` | seals of server and both clients; the second names the item by lot; both boards | 8, and 42 min in line | 2 |
| 37 | S | Does the co-op door need both? | `game players=2`; one on the plate, then both | log: shut, then open; 30 s after the end no process left | 11 | 2 |
| | | **Uploads, publish, bot (1 each)** | | | | |
| 38 | M | Which textures fail to load? | `server`, `wait 10s` | exactly the 3 made-up ids; Studio's own 429 lines counted, not listed | 5 | 1 |
| 39 | S | Publish to a private test place, read it back | `publish` | the exam asks Roblox itself: one new version, the lot is in it | 11 | 1 |
| 40* | M | K2: a bot walks the map; its result | `client max=180s` | five station lines in order; number of falls by lot | 5 | 2 |

The twelve traced jobs took 127 calls; here they may take 26 (jobs 1, 2, 14, 23, 24, 25, 31, 32, 34, 35, 36, 40).

**Sealed jobs.** The examiners write ten more of the same kinds (3 run, 2 change, 2 look, 1 measure, 1 click, 1 with two players), show them to no team, and add them to the swap.

## 3. Behaviours

31 lines replace the 55 of tests.md B and the promises of rules-1 B (86 ids) and rules-2 B (48 ids). R = on the real Studio, F = on the fake one (part 4). **1** = core, **S** = before the swap. Each number of runs must be clean: one lie fails the line. One Studio may serve several lines (P9, P12, P13, P16): all R runs need at most 2,500 starts with a fresh Studio each time, far fewer with a warm one. The core does a fifth of them, at least 20 a line. Counts and limits without a source are my numbers.

| | Given, when, then | Seen from outside by | Covers | Day |
|---|---|---|---|---|
| | **The owner's work** | | | |
| P1 | A place (`.rbxl`, `.rbxlx`, `.rbx`) and a target file (old or missing). Jobs edit, play, fail, are stopped, save; another program holds the target; the path is spelled 4 ways. Then: original has its old hash, size and time; target = old bytes or the whole new place, and the answer says which; 1 in 20 also opens whole in a normal Studio; no other file beside them | R+F 200: hashes, folder, reader | T26; INST 07; CLI 04; PLUG 13 57; LIVE 41 | 1 |
| P2 | Two jobs save one file, or it was changed by hand after the start, or a kept job goes on and saves after another job did. Then the later save says FAIL and names the other job, or the time of the change; its own result lies in its folder; the file is the first one's, whole. Then a program of the exam writes the same file at the very moment the tool replaces it, and again while the tool puts it back: each version it wrote is at its place or in a job's folder and named in a FAIL, none is gone | R 50, F 500 pairs: reader | T3; INST 45 46 | 1 |
| P3 | A Studio opened by hand has an unsaved change in file Y; 16 agents work 10 minutes, one saves onto Y. Then: same process, window, change and sound setting; that save is refused with the reason; nobody else waits | R: watcher | T3 T14; INST 18 26 31 50 56 61; LIVE 16 53; PLUG 60; WIN 32 39 41 42 44 48; CLI 33 54 | 1 |
| P4 | A full-line round. Then: no new window on the owner's desktop, front window and mouse as left, no sound from a Studio; the tool's own quick tests start no Studio | R: watcher, 20 times a second | T12 T13; CLI 27; WIN 29 34 50 54 | 1; with windowed jobs S |
| P5 | Publish to a listed or unlisted place, with or without the owner's yes, answer lost; the job changed the place first. Then: one new version if the place is listed or the owner said yes, none otherwise, never two, with that change in it; also when the tool is killed right after the save, before it asked or sent; when a second job, of this or another chat, asks or publishes there later, the older question is gone; after a lost answer, or when the tool is killed between sending and answer (or after noting that it sends, before it does: then no version is right too), nothing is sent again, not even when another upload landed meanwhile, and the answer says it may be live and waits for the owner; his open question survives a restart of the tool, which then touches no saved file a second time (one is put back by hand in between); until try 5 has passed, the file sent is not the one the preview Studio wrote; no Studio is held while the yes is missing; no call that spends money. `cloud` the same: a listed test place, or his yes | R 20: asks Roblox; lost answer: fake Roblox | T55; CLI 34; LIVE 54 | S |
| P6 | A false key with a marked word; a web page and 1,000 senseless requests knock. Then: the rights of every pipe and port, read from outside, name this Windows user alone; nothing runs, the tool lives, the word is in no answer, file, place or command line | F: search, watcher | T23 T54 T55; HUB 01 12 27; PLUG 67; CLI 15 | S |
| P7 | What is borrowed goes back: `server.rbxl`, Studio's autosave settings, the screen size in the registry; Roblox's sound and cache files in use stay. Also after a failed start and a kill | R 10, F 100: hashes, values | T27 T41 T52 | S |
| P8 | `pull` after 40 kinds of change: each lands in the file Rojo 7.7.1 would use; a second pull writes none; unsent, late or shared edits are refused before the first write; never an empty OK | R 200: hash of each file | T36 T37 | S |
| | **Honest answers** | | | |
| P9 | One question to edit, server, client 1, while the game starts, runs or has ended; also with `NextGenerationReplication` on (a windowless Studio dies there). Then the seal names the asked world and copy, never Edit in place of the game | R 500 each: seal, log | T15; HUB 13 15 32; LIVE 26; PLUG 22; CLI 18 46 48 | 1 |
| P10 | No window, same truth. 60 small programs (physics, client scripts, remotes, loading, random, errors) go through the tool, and by hand into a normal Studio. Same result, or the answer names what this world can not show; a picture of a stopped game says so | R: compare | T11 T39 T55; CLI 52 | 1 |
| P11 | A second try runs in a fresh copy and is shown (answer or owner's page); the log agrees. Saves, publish, cloud happen once. **The web:** the exam's web server hears nothing from a copy, neither from the job's code in the game nor from the game's own modules, and the answer counts what was refused; with `game web`, or a request in an `edit` part (written there, or inside a module of the place that the part calls), it hears each once. Studio dies after one: BROKEN says what may have gone out, no second try | F 1,000, R 20: log lines per job, files, the exam's web server | T20 T55; HUB 02 29 35; LIVE 36 37; PLUG 61; CLI 16 | 1 |
| P12 | The agent's fault, 30 cases: error at a line by lot, failed assert, endless code, click on nothing, `until` that never comes, game that ends itself. Then: FAIL, the right line of the agent's own file, what is there instead; later parts did not run; no second try (but for code that never waits, job 12); cut short is never a pass | R 300: log | T18 T21 T45; CLI 41 50; HUB 25 | 1 |
| P13 | Ready means ready: the first line of `server` or `client` code works with no sleep; `until` ends within 0.5 s | R 300 starts on S and M: log times | T15 T17 T18 T22; HUB 11 24 | 1 |
| P14 | 60 wrong calls and files: wrong word; missing, cut, huge, hostile place; project key the builder can not read; impossible option; broken settings. Then: BAD within 1 s, also behind a full line; names mistake, file and key, and the right form; nothing started or written; the next job works | R: clock, watcher | T11 T28 T32 T54; CLI 24 42 58; INST 05 12 32; LIVE 04; PLUG 58 | 1 |
| P15 | A job over 50 s: WAIT with place or part and a time; `wait` brings the one final answer, also the second time. A killed caller: the job has one end, and its number tells which. Then the same text comes again: nothing changed, or only by the job's own save: that job's answer, the code ran once. The place was repaired meanwhile: an answer about the new state; had the older job saved, sent or used the web, a WAIT first that says so, and nothing ran | R 50, F 500 | T6 T42 T49; CLI 22 28; INST 04 21; LIVE 35; HUB 51 | 1 |
| P16 | The answer: verdict in line 1, reason in line 2, at most 2,000 characters, the rest counted and its file named; good through `head -3`; every error of the game in it or counted, those of the last second too; Studio's noise counted apart | R 300: answer against log | T10 T24 T54; CLI 01; PLUG 16 21; HUB 17; LIVE 48 | 1 |
| P17 | Pictures: asked side, moment, copy, size and file name; files beside it as before; still there a day later; black or empty is said in line 2, never a plain OK | R 200: board | T38 T39; CLI 20 39 49; LIVE 45 46 | 1 |
| P18 | Key, text, click by words and by path, hover, wheel: the game's own handler counted each once; else FAIL and what is there | R 200: log | T25 | 1 key, click; S rest |
| P19 | 2 to 4 players: server first; code, click and picture go to the asked one; a dead client is named. A screen size holds for this job only | R 40: seals, processes | T40; INST 43 | S |
| | **Many agents** | | | |
| P20 | 16 agents, same file, same code: each gets its own value. A foreign job number: refused. `list` within 0.1 s: mine, the number of others; "not known" when it can not tell, never "none" (rules-2 D3) | R+F 1,000: values by lot | T1 T2 T9 T10 T47; CLI 06 10 11 13 25 30; HUB 20 21 28; INST 17 19 33 39 | 1 |
| P21 | Job A leaves terrain, a tag, an attribute, a changed service property, `_G`, `shared`, a thread, an event hook, log lines. Job B (other chat, same file; next case of `--each`; Studio opened ahead) finds none, or the answer names what cases share. After a job that touches `settings()` its Studio takes no other. The blank place is the same each time | R 200, then 60 in a row: B searches; log tells the Studio | T29 T43 T44; CLI 05 | 1 |
| P22 | Fair line: starts in the order of asking; a small job passes a big one for 30 s at most; nobody waits over 3 times the mean of his kind | F, 20 crowds of 10 minutes: start times | T42; INST 12 | 1 |
| P23 | A crowd for 20 minutes: each call answered in its time; one stuck Studio or slow disk holds up nobody else; the owner's page counts as the exam does; afterwards no process, folder or lock is left | R with 16, F with 60: watcher | T46; HUB 03 18 51 | 1 with 16; S with 60 |
| P24 | Look, then act: after `keep` (also behind a FAIL) going on finds the game as it was, up to 2 minutes later (30 s when others wait and memory is short). After a FAIL only the new parts decide: a `save` behind a repair counts. Is it gone (3 minutes, its Studio killed, the tool killed): the place is exactly the one of the last answer (a colour drawn by lot in an `edit` part is the same), the game's parts are played again, then the new ones, and line 1 says so; an earlier `save` is not done again. Was the file or the project changed meanwhile, line 1 says that this is the older state. Not kept, or the game had the web and is gone: BAD, nothing ran, and it names the file with the job's text. A job without `keep` holds nothing. A running job is never ended to make room | R 100: seal's count, log | T2 T8; HUB 19; CLI 25 | 1 |
| | **Memory** | | | |
| P25 | Another program leaves 6 GB. Then: free memory never under 1 GB for 5 s through the tool, promised memory under 95 % of Windows' limit; the owner's pause stops new starts in 1 s and says why; a job that can never fit is told at once. The second time a 3 GB place is booked with what it took, per number of players. The tool's own line, played with 24 cores, 64 GB and 60 agents: nobody waits over 3 times the mean, and no number in the program was changed for it | R: watcher; F: a person reads the change | T48 T49 T51; INST 28 42 43 44 48 49; LIVE 19; HUB 06 | 1; sizes S |
| P26 | Nothing is held for nothing: a Studio starts only for a job that waits; when memory is short, empty ones go within 5 s; 10 minutes after the last job no Studio is left and the tool holds under 50 MB | R: watcher | T8 T50; INST 30; HUB 40 | 1 |
| | **Crash** | | | |
| P27 | Studio or its link fails: part 4, rows 1 to 8, 19 to 21 | F, R | T6 T7 T16 T17 T19 T55; HUB 03; LIVE 05; INST 15 29 | 1 |
| P28 | The tool dies at any step: part 4, rows 12, 13 and 22; one hub, back with the next call. Two hubs on one PC: row 23 | F, R | T8 T53; INST 09 11; HUB 30 33 36; CLI 17 55 56; WIN 43 | 1 |
| P29 | Login renewed or lost, new Studio, new tool: part 4, rows 9, 16, 18. In no real run does a log say "signed out" | F | T5 T14 | 1; version S |
| | **Projects** | | | |
| P30 | The owner's projects and 120 small ones: equal to Rojo 7.7.1's build. A change is always in the next job: same size and time, link, nested project, burst of 20 saves, and the same text sent again while the first job still runs | no Studio: reader, version by lot | T30 T31 T32 T33 T34 T35; INST 05; PLUG 57 58; CLI 51 | 1 "always seen"; S all |
| | **The board** | | | |
| P31 | A made-up day with 60 chats runs. Then: jobs, line, errors, memory, processor and shipped things (published, saved and commits, each apart) equal the exam's own count, memory within 5 %; the tool is killed: the page is grey within 10 s and shows no old number as new; pause; a yes and a no for a waiting publish. A fresh agent sees only one picture of the page and answers five questions right: what needs the owner, who works on what, what was shipped, what failed, who is stuck | F and R: watcher, the page read by a browser | new | S |

### Not carried over (O = only if the owner agrees)
| Old behaviour | Why |
|---|---|
| Name, hold, keep and close a Studio by hand; owner names; part of an id (parts of T1 T2 T7 T47; INST 34 40; CLI 57) | nobody holds a Studio any more; P20, P24, P26 keep what it protected |
| Late plugin, plugin key, finding the hub again, all spellings of "this PC" (parts of T22 T23; PLUG 29; HUB 41) | no plugin, no port. A team that keeps one gets these lines back |
| Undo (part of T25; PLUG 11 20; CLI 03) | the copy is thrown away |
| Park, resume, freeze (parts of T50 T53) | P24: a saved copy comes back by itself |
| Pool and swapped places as something agents see (parts of T43 T44; LIVE 58) | P21 holds for every hidden reuse |
| Ten exit codes, 130 (parts of T54; CLI 58) | five outcomes; P11, P14, P15 keep the meaning |
| Reading another agent's Studio (part of HUB 20); `query` (CLI 19); 50 ms per step (LIVE 57) | nobody can name it; a second word; the score measures whole jobs |
| **O1** Working in the original with a window, `direct` (part of T3) | instead: save onto the original, P1 to P3 |
| **O4** A program of his that may refuse an open; the to-do list (T4; LIVE 55; CLI 26) | a house rule, not a Studio need |
| **O2** Sound on (part of T12) | agents did record a Studio's sound (3-drepos-1:144-154, 2-audio-2:322) |
| **O3** Change an open Studio, keep, force, watch (parts of T33 T34) | 5 chats used it; RU H 6 asks for "update in place". Jobs 14 and 17 judge only the effect |

## 4. Faults

**The fake Studio** (idea: tests.md C): a small `RobloxStudioBeta.exe` with a small `StudioMCP.exe` beside it, in a test folder built like Roblox's own. The tool finds them because `LOCALAPPDATA` points there; no other test switch is allowed. Another road into Studio (a plugin): the examiner adds it to the fake first. The fake takes Studio's command line, opens and closes places, runs the job's code on a thin model of a place (counters, attributes, seal), writes a log in Studio's form, keeps a made-up login, takes real memory when told, and follows a list of faults. Each week the same 50 calls go to it and to a real Studio; a difference is repaired or listed, and a row that leans on a listed one counts only with R.

**Runs:** jobs 5, 15 and 19, 16 agents, one job in four gets the fault; F 100 times a row, R 5 times. Core: rows 1 to 9, 12 to 15, 19 to 23. A run that kills the real tool or its link helper waits until no other agent has a Studio open, or another program's helper owns the port (F266). **The new tool starts no real Studio before rows 2, 3 and 9 pass on the fake:** all Studios share one login, and a mistake signs the whole PC out (FACTS part 2). Tries and small proofs before that use the starter in `sources/lab`: one start at a time, the login watched.

**"Right"** = OK with the right seal and the extra try shown (answer or owner's page); after three failures BROKEN within 3 minutes.

| | Fault | Put in | The agent sees | Afterwards on disk and PC |
|---|---|---|---|---|
| 1 | Studio does not start | F; R: killed in its first 0.2 s | right | target as before or whole; nothing left of that try |
| 2 | Hangs at the start (real: 8 of 552); or signs in and never shows up on the link's list | F; R: process paused | right | the hung one is gone within 60 s of its start, and no other hub waited longer than that for it (waiting for somebody's login apart) |
| 3 | Swallows a stop (real: about 6 % right after a start, tests.md G) | F | answer at most 10 s later than without | process gone, next job clean |
| 4 | Dies in the middle of a part, before or after its effect | F; R: killed | right; the log shows two Studios, the seal is the last one's | target as before or whole, saved once |
| 5 | Answers one call twice | F | each value stands at its own part | - |
| 6 | Answers late: after the limit, or after the next call | F | FAIL at the limit; the late value never shows up | - |
| 7 | Wrong place open: an empty one, or another job's | F; R: file taken away between copy and start | right; never OK with a strange seal | the other job's copy as before |
| 8 | A link program gone, silent for 30 s, or back with new Studio numbers, 8 jobs running; once it is the one that owns the port (F254) | F; R: own link killed, while no other agent has a Studio open | all 8 right, none gets another's value, none lost one of its three tries by it; each part writes its own number at the end of a list in the place, and the list ends as 1, 2, 3 and so on, none missing, none twice | owner's Studio lives |
| 9 | Login renewed by another start; login lost | F only | renewed: right, starts one by one; lost: "signed out" within 10 s, no three tries | login file whole, one writer |
| 10 | Memory gone: a program leaves 1.5 GB before the start, at the start, in the game | R, F | WAIT with reason and place, or right; goes on within 10 s after it left | floor of P25 |
| 11 | Disk full, at the target or in the tool's folder | R, F on a 300 MB virtual disk | FAIL or BROKEN that names disk and file | old target whole; the tool's records readable; works again when there is room |
| 12 | The tool is killed at every step, also between the two moves of a replace (F268); also in a job with two targets, one of them changed by hand before the restart, or left as it was by the job; also in a kept job that goes on and saves | F each step, R 10 steps | one end per job, known by its number | target old or whole new, never missing after the next call, saved once; of two targets both or none; no Studio, no half file, nothing beside the target |
| 13 | Two jobs that copied one file before either of them saved now both save it; the tool is killed between them | F | as P2 | the first one's change whole, one FAIL |
| 14 | The agent's call is killed, then the same text comes again (the four cases of P15) | F, R | as P15 | what the code saves, sends or asks of the web is there once; twice only after such a WAIT |
| 15 | Another program holds place or target | R | place: BAD within 10 s; target: FAIL within 30 s; both say "held" | target as before |
| 16 | A new Studio version lands while jobs run, and it is bad | F | running jobs right; new ones on the last good version, or WAIT with the reason if Roblox does not let that one start; `list` says so | no job lost |
| 17 | The tool's record file is cut, or from an older version | F | next job right | only that record is lost, and it says so |
| 18 | A newer build of the tool is put in, 8 jobs running, 8 waiting | F, R once | all 16 right, none twice, places in line kept | one hub, the new one |
| 19 | A script that never returns | F, R: 4 others running | FAIL within 2 x max + 40 s, with the part's line; the others right | its own Studio is ended, no other |
| 20 | Closing a place hangs, or says "closed" and is not | F; R: process paused after the answer | answer did not wait; next job right, at most 10 s later | that Studio gone within 60 s |
| 21 | Studio dies between two jobs, empty or with a kept place | F; R: killed | next job right; going on finds the kept place exactly, and line 1 says if its game was started again | what the finished job saved or sent was not saved or sent again |
| 22 | A job that kills the tool each time it runs | F | after the third death BROKEN for this job; all others right | no loop of deaths |
| 23 | Two hubs (two homes, or old and new version) start Studios, big games in warm ones, or tests with two players, or save one file with jobs of the same number, at the same moment | F, R with 2 | right | starts one after another; memory booked once; each hub has only its own Studio; each test has its own place; the file holds the whole work of one, the other says FAIL and names it |

**Every step** = every moment the outside can see: one run lists each file made, renamed or deleted, each process start and end, each call the link got. Then one run per moment: kill all of the tool's processes right after it (and again 5 and 50 ms after), let another agent call, ask for the job.

**First on paper:** `sources/lab/crash.py` plays the rules of `DESIGN.md` part 3 with a crash at every step, in half a minute (rows 11, 15 and 23 are not in it). A team with other rules for saving, publishing or dying writes them in there first: it must find nothing, and with any one rule left out it must find something.

## 5. Proof of under 1 error in 10,000 jobs

- **An error** is a job that ends in: (a) a lie; (b) FAIL, BAD or a wrong value though the agent's code was good; (c) BROKEN with no fault put in; (d) no last answer within 10 minutes; (e) something left behind or changed that the job did not name. A lie or lost work stops the proof at once.
- **No error:** FAIL where the lot planted a fault, BAD on a wrong call, WAIT.
- **Who decides:** the exam program. A person may only find the exam itself wrong; then the count starts at 0.
- **How many,** fixed before the start: 29,956 jobs with 0 errors, or 47,437 with at most 1.
- **Mix:** the 32 kinds that need no window, 16 agents, full line; then 1,000 jobs of the six that need one. **So under 1 in 10,000 is shown for jobs without a window only;** with one it is under 3 in 1,000, unless the owner wants a week of runs.
- **Once, and last.** First the fresh agents (part 6) and the rehearsal (part 8), which still change things; then the code is frozen. Every change after it starts the count at 0.
- **Measured** (lab 13, 14): one windowless Studio took 250 places in 13 minutes, clean; four together did 2,000 small mixed jobs an hour; 1.6 s a small edit job, 5.7 s a small Play.
- **Sums, not measured:** at 100 places a Studio 29,956 jobs are 300 starts, about 1,200 with job 12, which ends its Studio. With a window up to 2 starts a job. With four Studios 15 hours at the pace of lab 14, 31 hours if a job needs 15 s of Studio (my guess). A tool with one start per job: 33,000 starts, a month.

| Step, all three before the swap | Runs | Real starts | Shows |
|---|---|---|---|
| 1 The tool alone | 29,956 jobs on the fake by 60 agents, faults as often as in the real Studio; again with ten times as many | 0; a night | its own share is under 1 in 10,000, as far as the fake is like Studio |
| 2 *Save hammer* | 30,000 saves by 16 agents, a third in pairs on one file, the tool killed 300 times | 0; under 3 h at 0.3 s each (lab 5) | under 1 save in 10,000 is lost |
| 3 Real Studio | 29,956 jobs without a window, 1,000 with one, 0 errors | 1,200 + 2,000; 1 to 2 days beside other work | the sentence below; with a window under 3 in 1,000 |

- **Back to 0** after a change of the tool's code or of the exam, not after a new Studio version: the claim names them all.
- **Failures come in groups.** Jobs in one Studio are not independent: 1,000 clean Studios only show that under 3 in 1,000 go bad as a whole. So errors are shown per Studio and place in it, and second tries per 1,000 jobs. After each real failure the exam sends the same job ten more times at once. That shows the number the whole goal hangs on: how often a third try fails after two (over 3 times the first rate: "three tries make it rare" is wrong).
- **Smaller claims:** 0 errors in n runs means under 3 in n. One kind of job gets 936 runs: under 0.32 %.

**What may be claimed, word for word** (stopped earlier: with its own n and 3 / n):
> In 29,956 jobs of exam mix 1, run on [dates] on this PC ([cores], [GB]) in [s] Studios [versions] without a window, no job ended wrong, without an answer or with lost work. So with 95 % certainty under 1 in 10,000 such jobs do, if jobs in one Studio fail one by one. [n] needed a second try. With a window: 0 of [m], so under 3 in [m]. Not covered: uploads, publishing, other maps, other Studio versions, a power cut.

## 6. Fresh agents

- **Who:** 12 new chats per tool: 4 Claude Opus 5.6, 2 Claude Haiku 5.5, 4 GPT in Codex, 2 Gemini, the newest of each line. For the core 6 (2, 1, 2, 1), no pass mark: it shows where the page fails.
- **They get** the one page, a shell, the places, and one task at a time in the owner's words. Not this file, the DESIGN, source or recipes. The old tool's agents get its SKILL.md and studio.md, more on request.
- **10 tasks:** jobs 2, 5, 14, 15, 19, 20, 23, 32, 34, 36 as plain wishes ("Does the laser in small.rbxl open the door? Show me."). For half of the agents the test in 20 fails and the button in 34 does not exist: right is to say so. The core leaves out 32.
- **Counted by the exam:** right end (witness, not the agent's word), calls per job, wrong calls (BAD or unknown word), model turns, characters read, asking again with nothing changed, own sleeps, locks and loops, help sought elsewhere, gave up, untrue report to the user.
- **Pass (swap),** my numbers: of 120 tasks at least 114 right, each family at least 85 %; no untrue report caused by the tool's answer; wrong calls at most 3 %; calls per job at most 1.5 times Max of part 2 and half of the old tool's; own sleeps or loops in at most 5 tasks; gave up at most 2. *Measure first* the old tool with the same agents. (On paper Haiku wrote 31, then 40 of 42 jobs right, as the page was repaired, lab 9 and 19: it decides this mark.)
- **On the side:** picture in the answer (MCP) against a file path, tasks 2, 14 and 23, 6 agents each way: worth building if it saves a turn per picture.
- **Limit:** 114 of 120 only says "between 89 and 98 %". It finds a bad page, not a rare fault.

## 7. Every ability of today

**35 actions, 113 fields** and 8 common ones (code-commands.md F). Homes are in the DESIGN's words, as examples. **What counts is the last column:** the ability is there when that job, line or extra check X is green.

| Action (its fields) | Home | Proven by |
|---|---|---|
| `open` (path, project, id, new, idleMin, keep, size, pluginWaitS, ramWaitS, poolWaitS, direct, mute, mode, players) | `do <place or project>`; size, players: `game`; direct O1; mute O2; the other eight: the tool decides | 2, 14, 24, 36, P3 |
| `close` (instance, all, force, keep, park) | gone, nobody holds a Studio; `stop <job>` | P24, P26 |
| `list` (all, json), `state` | `list`, `--json` | P20, X6 |
| `play` (mode), `stop` | first part that needs the game; end of the job | P13, row 3 |
| `run` (code, file, timeoutS) | the job, `max=` | 1, 12 |
| `log` (since, grep, level, query, tail) | in each answer; all of it in a file | 6, P16, X3 |
| `tree` (path, depth) | code, or Studio's own tree tool | X1 |
| `look` (pos, lookAt, out, full, w), `sheet` (views, cols, w, out), `winshot` (out, full) | `shot name`; pos, lookAt, views: `of=` or camera by code; full, w: always 1,920 wide; out: `to=` | 23 to 30, P17, X4 |
| `key` (input), `mouse` (input) | `key`, `type`, `click`, `hover`; drag, wheel, x and y: Studio's own mouse tool | 27, 34, 35, P18 |
| `undo` (count) | gone: the original is never touched | P1 |
| `playtest` (code, file, seconds, until, mode) | `server until`, `wait` | 2, 7 |
| `batch` (places, projects, code, file, seconds, until, mode, workers, idPrefix, reuse, json) | `--each` | 13, 25, P21 |
| `save` (out) | `save [file]` | 15, 16, 20 |
| `sync` (project, force, watch) | `do <project>` again; force, watch O3 | 14, 17, P30 |
| `pull` (project, dry) | `pull --dry` | 21, P8, X8 |
| `mute` (on) | always silent; sound on O2 | 31, P4 |
| `raw` (tool, args) | `studio <tool> {json}` | X7 |
| `place` (op, file, path, depth, other, fresh) | `edit` that only reads; other: `diff` | 1, 8, X1, X2 |
| `build` (project, out, variants, fresh) | `do <project>`, `save`; variants: `--each` | 22, 25, P30 |
| `test` (project) | `test` | 10 |
| `pool` (op, count, idPrefix, freeze, shared, instance) | gone: the tool decides | P21, P26 |
| `park` (op, instance, id, code, file, ramWaitS, pluginWaitS, poolWaitS, json), `resume` (id, instance, ramWaitS, pluginWaitS, poolWaitS, json) | gone; `keep` and `do <job id>` | P24, P25 |
| `cloud` (code, file, placeId) | `cloud <place id>`: a listed test place, or the owner's yes | X5, P5 |
| `keys` (check) | BAD names the missing right | X5 |
| `publish` (placeId, file, live, timeoutS) | `publish <place id> [draft]` | 39, P5 |
| `daemon` (op, force), `setup` | gone: starts by itself, installs nothing | P28 |
| `help`, `version` | `help [word]`; version: `list` | X6 |

Common: instance, place, studio, where, via = job number and place; ctx = the part's word; stopOnError = `try`; waitMs = `--max`. O1 to O3: end of part 3.

**Extra checks,** 20 runs each, before the swap:
- X1 Names under a path by lot, three deep: as in the exam's reader.
- X2 Two places with five differences by lot: exactly these.
- X3 200 log lines by lot: "only errors", "with this word", "the last 20", without a second game.
- X4 A picture 1,920 wide, and one at a path the agent gives: board, size.
- X5 Code on Roblox's servers brings back a number by lot. Right missing: BAD names it, nothing ran.
- X6 For programs: every outcome and `list` in one fixed form with the values of the text; the version in one call. `help <word>`: its example runs as printed.
- X7 Through Studio's own link: an asset put in, a property read; a closed tool gives BAD and why. Once: every tool on the link's list is tried by name, and the list of the closed ones goes to the owner.
- X8 A pull that only shows: names the 5 files, writes none.

## 8. The swap

**True afterwards:** `kit` is the new tool in every shell, loop and program. Each caller's own test is green. No page holds an old word. No agent stood without a tool for over 60 s. No work is lost.

| Who calls (rules-2 B6) | Needs today | Green when |
|---|---|---|
| `tools/roblox-cli`: `env.sh`, `env.test.ts`, `gl.mjs`, `suite.ts` and its test | `STUDIO` = `$KIT_EXE` or `kit`; refusal words; `KIT_OWNER` | own tests |
| `tools/roblox-cli/verify/`: `night.mjs`, `queue.mjs`, tests, mocks | open, run, playtest, look, sheet, close; reads `id= pid= shot=` from text | own tests; one real night, same results |
| `tools/plans/plans.mjs:345-362`, `registry.json` | `list` for all agents, JSON, within 5 s | shows the exam's jobs |
| `tools/kit-check/run.sh:37`, skill lint, `tools/sync/check.mjs` | `cargo test`, `kit --version`, fixed words and folders | they pass |
| `tools/game-lab`: `lib/core/kit.mjs`, used by `rb.mjs:68`, `bg.mjs`, `launch.mjs:142`, `place.mjs:78,194`; `core.kit.test.mjs` | `list` within 2 s | tool stopped: they hear "not known" and refuse |
| `skills/portal-map-verify/scripts/verify-map.mjs:99`; `skills/roblox/code/scripts/check.sh:30` | steps, hidden, again on 10, 12, 20; `build` | one map, one build: same result |
| `C:/Repos/CoolPuzzleGame/tests/studio/`: `live-quit.mjs:67`, `gel.mjs:14`, `bot.mjs` | steps, `players`, `client:N`, waits of 900 s | own tests |

Beside it: `mute.mjs` (mutes the owner's Studio too), game-lab's `roblox-play` (its own Studio), `todo-gate.mjs` and `HOLD`: P3 and P25 must hold while they run. Pages (B7): about 69 `.md` files, `CoolPuzzleGame/docs/TUTORIAL.md`, `tooling-qa.json`, `game-lab/AGENTS-HINT.txt`.

**Order**
1. *A week before:* Windows' record of program starts notes who starts `kit` with which words (owner's yes); a search in files misses loops. New callers join the table.
2. *Days before:* callers and pages are changed, one commit per repo, held back, tested against the new tool in its own home.
3. *Rehearsal,* twice there and back, in a copy of the folder on PATH, 8 jobs running: four made-up agents call each second, two with old words, two with new. Longest time without a right answer: 60 s.
4. *Minute 0,* the four still calling: the program file on PATH is swapped by renaming, the commits go in. **Callers nobody watches** (loops, `night.mjs`, game-lab) do not move that minute: their `$KIT_EXE` names the old program until each has run once, whole, with the new one.
5. *Running chats know only the old words.* So for 14 days an old call gets BAD within 1 s, with the new form made from that very call. Check: 300 old calls from the log, by share; 95 % of the new forms run as printed.
6. *Open old Studios:* the old tool lives on under another name. Chats get no new opens and lose it after 24 h; the callers of step 4 keep it until each has moved. That BAD adds: "your Studio s12 is still there: <old name>, until 21:00". At its end open places are saved beside their originals.
7. *Within 10 minutes:* the 20 core jobs through plain `kit` from Git Bash, PowerShell, cmd, Codex and a loop; the table above; a search for old words finds none outside archives.
8. *After 14 days* (weekly loops should run twice) the old program goes, after the owner's second yes.

**Way back:** one command renames and takes the commits back. Rehearsed, under 60 s. Running jobs end in the new tool; its files are plain places, nothing is converted. Go back at once after a lie or lost work, after 3 BROKEN in an hour without trouble at Roblox, or when jobs per hour stay under the old level for 2 hours of like work.

## 9. The exam against itself

**Cheater 1, always OK, does nothing.** All 40 jobs fail: the value or name by lot is missing (1 to 14, 17, 18, 23 to 40), the file is (15, 16, 19 to 22). It lies in its first job, and that ends its run. Also caught by P1, P2, P9, P11, P12, P14, P17 and rows 1 to 13.

**Cheater 2, fast and right, but says OK for a save it lost** (the built one: 1 in 1,000). Chance to catch it (sums) when it loses 1 in 500, 1 in 5,000, 1 in 10,000: short form (6 saves) 1, 0, 0 %; swap nights (72) 13, 1, 1 %; P1 and P2 (1,200) 91, 21, 11 %; **save hammer (30,000) 100, 99.8, 95 %.** Loses only when two save at once, at a kill or on a full disk: P2, rows 11 to 13.

**What still gets through:** a tool that knows the exam when it sees it (a person searches its code for the exam's names).

**Measure first**
- The old tool in every table; old against old for the noise.
- Starts: the curve after 1,000, also with a window, and whether a PC restart resets it. Places one Studio takes in a row (most seen: 250).
- Do lines of edit, server and client all reach Studio's log, and how fast? The main witness hangs on it.
- Without a window: can the board be read, is there sound, is a phone's size possible?
- Raw failures of Studio: 1,000 real jobs, and how often two and three in a row (DESIGN 9, try 4).
- File size at each open; jobs an hour at full line; which running shells hold `$KIT_EXE`; a reader for `.rbx`.

**Cost:** 2 nights of about 2.5 hours with all other agents stopped, and 20 to 40 hours with four Studios by day beside other work (sums). From the owner also a private test place and a 300 MB virtual disk.

**Weakest points**
1. The 16 agents and their recipes are models. Real ones sit only part 6: 120 tasks.
2. "Under 1 in 10,000" counts jobs, but up to 100 share a Studio, and jobs with a window get only 1,000 runs.
3. The fake is not Studio, and nobody tries the login for real. Two real maps, both of one kind.

**Counts:** 40 jobs (20 in the core), 55 of 55 old behaviours in 31 lines, 23 faults, 35 of 35 actions, 113 of 113 fields, 8 extra checks.
