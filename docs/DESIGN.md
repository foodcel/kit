# How kit works

23 Dec 2026. `F12` = fact 12 in `FACTS.md`. What an agent sees is `../PAGE.md`.

## The idea in six lines

1. **A job is a folder.** The call makes it, the hub plays it, the answer lies in it. No pipe, no port, no database: whoever wants to know what happened opens the folder.
2. **A Studio belongs to nobody.** It runs without a window and takes one place after the other, always a copy (F222, F234). It is thrown away behind the job, or used again when the job has changed nothing in it (F288).
3. **The job travels inside the place.** One trip carries all `edit` parts and plants the `server` and `client` parts as scripts. The game plays them in order and writes each value into Studio's log, where kit reads it 20 to 40 ms later. Clicks and keys are scripts like all else (`input.luau`); only a picture comes from outside and needs a trip of its own.
4. **Nothing leaves the copy until the whole job has passed** (but for a picture's `to=` file, which is there at once). So when Studio fails, kit throws it away and plays the job again, and nobody notices.
5. **The answer goes out first,** then the place is closed, then the next one is opened, so it lies ready while the agent still thinks.
6. **As many Studios as memory and processor carry,** one more for each job that waits. No fixed number.

## The folders: all there is to know about a job

```
%LOCALAPPDATA%/kit-jobs/       or KIT_HOME; one hub for each home
  hub.lock                     held by the running hub (File::try_lock), taken before it looks at anything. Nobody can take the file away while it is held
  pause                        the owner plays: no job begins, empty Studios go
  floor                        the owner gives us the PC for some hours: a number, so many GB stay free instead of 6. It counts for 90 minutes after it was last written
  kit-<time>-<size>.exe        the copy of kit.exe that the hub runs from, so installing never meets a file in use
  hub.log                      only when kit itself has a fault: the last words of a thread that fell
  now.json                     once a second while the hub works: its exe, Studios (job, since, GB, processor), who waits, what is wrong
  line/812                     an empty file: job 812 has no answer yet. The promise
  same/<key>                   chat, folder, text, which place and which job of the call: this was asked and its answer not read yet. The same call again finds its job here, also in a later version of kit: never change how the key is made
  same/<key>.read              an agent has printed the answer: the same call, begun after this, is a new job
  same.lock                    held for a moment by whoever makes or takes a key
  last                         a hint where the next free number is
  copies/<number, size, time>  one copy of each state of a place: the same state is linked, not read or written again
  open/                        the copies that lie open in our Studios
  jobs/812/                    made by the call; the number is the first free one that `create_dir` gives
    call.json                  chat, folder, which job of the text, the place's path, what it saves and onto which copy, when
    job.luau                   the whole text of the call as the agent sent it, so every line number is his
    place.rbxl                 the untouched copy of the place, or the built project; `over1` the copy of another file a save goes onto
    tries                      one letter for each beginning, written before it begins; `died` says why the last one failed
    once                       from here on it must not be played again (publish, cloud, the web)
    stop                       somebody wants it to end
    played.json                it needs no Studio any more: its parts and what is left to do (diff, cloud, publish, pull, the owner's yes)
    asks, yes, no              kit's question to the owner, and his answer
    answer.json                the end: verdict, parts, times. Can be made only once, and in one move with the saved file
    saved.rbxl                 what the job made of the place; pictures, the game's prints. The undo of a save is place.rbxl: the save went onto exactly these bytes
  days/2026-12-23.jsonl        one line for each finished job: the board reads it, the line learns sizes from it
  studio/<version>/            our own copy of Studio's folder. What runs from there is ours, nothing else is
  built/                       the last built place of each of the last five projects: nothing has changed, so Rojo is not asked
  packs.json                   the maps of surfaces and the pack Roblox made of them once, so that Studio finds nothing to upload
  start.lock                   held by the call that starts a hub: sixty that wait start one
  key                          the owner's Roblox key, only for publish and cloud. Nothing prints it
  published/<place id>         the jobs that have sent a file there, the newest last: an older one may not send after it
  by-studio                    the prints of all files that Studio's preview version wrote and that left a job: none of them goes live
```
The hub sweeps at its start and every ten minutes: of a finished, read job that saved nothing the place copy goes after an hour (the folder, answer and pictures stay three days); jobs older than three days go; do all together hold more than 20 GB, or has the drive less than 20 GB free, the oldest answered ones go sooner, never one younger than an hour or one whose answer nobody has read. What waits, is held or asks the owner stays. With less than 5 GB free no job begins.

## The life of a job

Each step with the function that does it. Read them in this order and you know kit.

```
the call: kit do Town.rbxl job.luau                                                          main.rs, one process, ends with the answer
  1  split            which words are places, which one is the text
  2  job::read_on     the text becomes jobs and parts. Something wrong: BAD at once, with no folder and nothing in the line
     plan             what the job saves and onto what; are the places there, may they be written
  3  lay              copies the place while nobody can write into it (Home::copy), or builds the project (pull::build)
  4  Home::make       the promise: same/<key>, then line/812. The same call sent again finds its first job here
  5  wait             sleeps until a line goes, looks for answer.json then and once a second, for 50 s; starts a hub when nobody holds
                      hub.lock (wake)
the hub: one process for each home                                                           hub.rs
  6  Hub::lead        its first thread wakes for the new line (win::Watch) and sees what the job needs (look). No empty Studio is there:
                      one more, if there is memory (line::room) and processor (line::pays) for it
  7  Chair::work      each Studio has a thread of its own, and it takes the next job itself (take, State::pick, line::next). One letter
                      more in `tries` (begin); three stand there already: BROKEN
a Studio: it belongs to nobody; one with a window plays its job and those at the same place  play.rs, studio.rs
  8  Studio::open     a copy of the copy; or the place that lies open, when it is the same and no job has changed anything in it
  9  Play::run        the `edit` parts in one trip (edit); the save (save); then our two scripts, with the agent's code in them (scripts)
 10  Play::game       the game starts and goes through its parts by itself. We read their answers in Studio's log (listen, hear). A picture
                      comes from outside, and the game waits for it (outside, shot.rs)
the end                                                                                      hub.rs, finish.rs, save.rs
 11  finish           diff, pull, cloud, publish need no Studio: such a job goes on in a thread of its own (without_studio), its Studio is free
 12  save::commit     the saved files and answer.json in one move of Windows; nothing to save: Folder::end. The line goes at the next look
 13  Chair::work      only now the game goes, and the place with it if the next job wants another one. Nobody waits: the place is opened
                      ahead, for the next call
```
Studio reports a Luau spelling mistake as `BAD`. A test with several players may already have started.

**A start of the hub looks at every `line/*`, and that is the whole recovery:**

| It finds | It does |
|---|---|
| `answer.json` | only the line was left: takes it away. Was there a save, it is in: file and answer are one move |
| `played.json` | the Studio's part is done: goes on with what is left |
| `once` | `BROKEN`: says what may have gone out |
| three letters in `tries` | `BROKEN`: this job has ended the tool or its Studio three times; `died` says how, one line each, also those that cost no try |
| a file that is there but can not be read | counts as there: never played again, the answer names the file |
| nothing of these | plays it |

- **Studio dead, hung or talking nonsense:** end it, take another, play again, three times at most. Hung is one that has read no message of the link, which sends one every 5 s, for 60 s in which kit has listened, and has used less than 0.8 of a processor on a PC that is not full (F388). Two deaths are no fault of the job and cost it no try, five times at most: the game of the job before does not end (F301, F325), or the link helper that all our Studios hang on has ended. A job that has lost three tries comes back BROKEN with every death, and with how often kit itself ended under it. Code that runs on and on without a wait is no such case: Studio's log says which line it is (F327), so the job fails at its first try, on the server of a game after 10 s and with a sound Studio.
- **`kit do j812`** while that game is still held: the new parts go to that Studio. Later, within the hour (or as long as its place copy stays): it is a new job, made of j812's place and text (without its `save`, `publish`, `cloud`) and the new parts behind them.
- **The same call sent again** (F198: a shell dies, the agent repeats itself) finds its job through `same/` and prints that answer, until somebody has read it; also when it had begun before that and came late. Else an edit would go in twice: the second copy already holds the first one's save. Has the place changed since, and not by that job, line 1 says so. `BAD` leaves nothing behind.
- **A new kit:** the hub runs from a copy of the exe, so installing never meets a file in use. The hub looks at that exe at least once a second. Is it another one, it goes on until a moment when no job plays, no game is held and no Studio starts, 20 minutes at most (F396). Then no job begins any more, uploads that run come to their end, it goes, and starts the new one itself if jobs wait. Until then the old kit plays what the new one's callers send.
- **The owner's window** (foodcel/kit-rbx-interface; `kit window`, or a click on `kit.exe`, starts it): a program of its own that reads `now.json` and the folders once a second. Not in the hub: that one goes ten minutes after its last Studio and at each new kit, and its Studios die with it, so a window that falls would take the tests along (killed 19 times while four real jobs played: none of them heard of it). It runs from the installed file; an update puts that under another name (Windows allows it, overwriting not) and the new one in its place. While it can be seen, the window looks there once a second. Lies another kit there, and he has not touched the window for ten minutes (bringing it back counts as touching), then it calls the new kit's window by its own number and process. That one comes up right behind it and closes it: no gap, nothing jumps to the front. Does the new one not come, the old one stays; has he closed the old one meanwhile, none comes.
- **Who is next** (`line.rs`): the chat with the fewest running jobs, then the one served longest ago; of its jobs one whose place lies open here, then the oldest; but none passes a job of its chat that was sent more than 60 s before it (in the night to 24 Dec one waited 212 s behind younger ones). A job without room is passed by smaller ones, for two minutes. After that only a Studio that is open already passes it, and only with a job that does not hold it up: it must find its room as soon as if that Studio went, now or at the end of any one job that is enough for it (`leaves` in `hub.rs`). That holds until it has begun: its room may be there already when the next small job asks. Before that rule four games with two players, one after the other, left the rest of the PC empty for 130 s (25 Dec). One Studio starts at a time.
- **Memory** (the owner's rule): one single job may run as long as 3 GB stay free, a second one needs 6 GB. That counts twice, each for itself: for free RAM, and for what Windows can still promise, of which a Studio takes 0.8 GB more than it holds, one with a window 1.5, also the one from which Edit starts a test (F397). When the second runs out, Windows refuses memory to every program on the PC. What a job will take counts before it begins: the most of the last five jobs on a place of that name and about that size (not that path: each agent has a copy of his own); never seen, what a 19 MB map took, and more for a town with more things in it (a guess, F355: the number of things stands at the beginning of the file). Of the jobs that are such a guess on a town of more than 25 MB only one begins at a time: the next one after its end or its first minute, and then with no less than it holds; smaller jobs pass them. A free Studio takes the next job at once, so another one starts only when that still leaves it its share. Before that rule 24 small jobs at once with little memory started 16 Studios; eleven found no room for a job, went within 12 s and had burnt 87 core seconds: 190 s. With it 8 Studios, 97 s (23 Dec, the owner's other Studios beside it). One Studio may take 8 GB, and 4 more for each 19 MB that its place is bigger; a test with two players 13, and 18 when Edit starts it (F398); one with a window at least 4.5 more than such jobs have held (F404): a job that eats memory ends itself and not the PC (F331). Was that the end of its second Studio, too, the answer is a FAIL that says so.
- **Two or more players**. On the first try kit plants the scripts in a quiet binary copy and starts the server, which starts the players (F376). XML places and jobs needing Edit, a special screen, the web or a previous job keep the first Studio. If the direct start fails, the next try uses Edit too, so it can point to a spelling mistake. After two failed starts, spelling mistakes aside, the hub uses Edit until it restarts. These Studios run from a second copy, `studio/players/`: a switch counts for every Studio of a folder, and there 40 panels of Studio's window stay shut, by a list that Roblox has itself (F383).
- **The roof** (`line.rs`): no fixed number. Roblox itself lets 12 Studios run on one PC, fewer when 2,000 MB for each are more than it has (F349). Ours without a window need less than half of that, and both numbers are settings of Roblox's own: in our copy of Studio they stand out of the way. So memory and processor decide how many run, and when the PC is ours (file `floor`) the roof above them is three Studios for four processors: with one for each, games stood still for seconds and no more jobs came out (F350, F351). By day it is two of three that Roblox lets run (8 of 12): the owner's own Studio still asks Roblox's question, and it and a test of his with two players (4) always find a place. When the owner's hours are over, those that are too many go after their job. A game with N players reserves N + 2 places from its start, enough for a second try through Edit. Idle Studios go for a job with a window that finds no place. A game that needs more places than the hour allows (7 or more players by day on this PC) gets FAIL at once, with the number that fits. Should Roblox take its settings away one day, a Studio that is one too many ends at its start, the board says why, and kit tries again only every 20 s.
- **A Studio with a window** keeps its place for life (F265). When its job has changed nothing it plays those that want the same place on another screen, by the same rules for memory and turns as all others, and for a minute only while others wait for a window, or a job without one has waited for two minutes. While its job is younger than 30 s, the next one at the same place waits for it: a new Studio is not there sooner. Four screens of one place in one call, PC 100 % full: 151.7 s with four Studios before, 38.2 s with two now, 46.5 s with one when memory was short (23 Dec).
- **An empty Studio** goes after ten minutes, sooner when less than 6 GB are free (all but one, after ten seconds) or 3 GB (at once). And when a job with a window finds room only without it. A held game stays two minutes; when others wait, as long as its job took, but at least 30 s.
- **A picture** is 1280 wide: an agent pays for each dot it looks at (F108). One with a file name of its own (`to=`) is for others, a thumbnail say, and keeps Studio's 1920 x 1080. A piece of the screen keeps its size.

## The files

| File | Does | Lines without tests |
|---|---|---|
| `main.rs` | the commands; makes the folder, waits, prints | 568 |
| `job.rs` | text to jobs and parts; everything that can be `BAD` | 643 |
| `hub.rs` | one thread for each Studio, one that decides how many there are | 1192 |
| `finish.rs` | what comes after Studio: diff, cloud, publish, pull, the save with the answer | 194 |
| `folder.rs`, `answer.rs` | the folders above; the answer and its text | 509 + 182 |
| `line.rs` | who gets what next, is there room: plain functions, tested with thousands of made-up days | 209 |
| `studio.rs` | one Studio: start under the PC's lock, find its number, open, close, end | 726 |
| `link.rs` | talks to Studio's own link, `StudioMCP.exe` | 156 |
| `log.rs` | reads Studio's log: signed in, place open, prints, errors, our values; and what must never stand there | 124 |
| `play.rs`, `play.luau` | plays one job in one Studio | 914 + 380 |
| `save.rs` | the new file goes to its place, never over somebody else's work | 116 |
| `shot.rs`, `shot.luau` | pictures: aim, wait until drawn; `picture` in `win.rs` cuts and shrinks | 114 + 229 |
| `input.luau` | clicks, keys, typing: how a player finds and uses what is on the screen | 420 |
| `window.rs` | the few jobs that need a window: a phone's screen, more players | 308 |
| `place.rs`, `pull.rs`, `tree.rs`, `surfaces.rs` | place files and projects, without Studio | 662 + 488 + 298 + 362 |
| `cloud.rs` | publish, code on Roblox's servers | 468 |
| `win.rs` | every call to Windows | 578 |
| **all** | | **9,840**, tests 3,127 more (the old tool: 33,364) |

## What decides the speed

| Step | Lowest time (measured on real Studios) | How kit gets there |
|---|---|---|
| start a Studio | 2.0 to 3.3 s, 4 core-s | rarely: one takes a hundred places |
| open a small place | 0.6 to 1.1 s; 6.5 s while Roblox refuses the assistant service (F278) | behind the last answer: the place used last lies ready as a fresh copy, if its stamp still fits; never while a job waits. Has a job only read a place (`tree`, `diff`), that one, in an idle Studio or a new one, as long as 6 GB stay free |
| open a 19 MB map | 1.1 to 2.7 s | the same |
| edit and read | 0.02 to 0.05 s | one trip for all parts |
| start a game, first value | 2.2 s through the log (3.0 through the link, 3.9 when Studio says "started") | parts lie in the place before the game starts |
| wait for a character | 0.3 to 1 s, for ever on a map that spawns nobody | only when a part needs one (a click, a key, text, a picture, or code that names the character or the screen: `scripts` in `play.rs`) and the place spawns them by itself, 5 s at most |
| close | 0.5 to 1.2 s; the big map took 5 to 13 until its surfaces stayed out of Studio (F289), a town of 53.5 MB 7.0 because Studio saved it | after the answer, over the running game (F306). From 4 MB on all of it is marked first as not to be saved: the town 1.7 s (F338). Not at all when the next job wants the same place: 10.1 s from job to job on the big map, not 14.6 (F324) |
| an open place, an idle game | 5 to 9 % of a core; 23 % at 240 frames a second, 11 % at 60 | 240 all the same: each trip and each step of a loading game waits for a frame, so 60 cost 15 % of all small jobs and up to 10 s of a real map (F344). Set in our own copy of Studio's folder, with Roblox's own switch file |

## What must never happen, and what stops it

| | |
|---|---|
| A full PC gives Studio no turn for 15 s, and a wait is over before the game had a second frame: a wrong FAIL (F346) | every wait in the game goes by the game's own clock (`clock` in `input.luau`): a frame counts for a quarter of a second at most, and no wait gets more than a minute longer by that. A FAIL from a Studio that had no turn is not believed the first time (`starved` in `play.rs`), nor one of a game that fell half a second behind the wall on a full PC: a frame moves it by 1/15 s at most (F351). Fails the second play the same way, the answer says so and names the job first, not the PC (F395) |
| Behind all other programs our Studios get no turn when those fill the PC; beside them the owner feels us (F347) | behind them, but beside them while others take more than 85 % of the processors (`beside` in `line.rs`) |
| Two Studios renew the shared login at once and the whole PC is signed out | one start at a time on the PC, the next only when every young Studio has signed in, one that has not even a log for 15 minutes, too, and after a slow start no game with players begins at an old login (F401); nobody is ended in the middle of a sign-in, so a Studio gets "end with the hub" only after it (F20 to F24) |
| Nobody is signed in to Studio, or another account is, where the link is off (F33, F363): kit tried for ever and blamed Roblox | the reason of each waiting job and the app say that the owner has to look at Roblox Studio, and what to do there; kit touches no login and none of his settings. No try counts against a job, and all go on by themselves |
| Another account is signed in: a Studio of ours updated itself to the public version, which has no windowless mode, and the owner's Studio went along (F364). Even when he is back in his own, the PC's line stays the public one until his Studio is opened again (F372) | our folder has no updater. Where Roblox does not send the early access, our copy brings its settings along (`switches`). A version that came with a window gets a mark after 10 s, and kit takes another one (`newest` in `studio.rs`); when all have a mark, the reason names the owner's sign-in and a new try comes every 90 s. The last one that ran without a window stays until a newer one has done so |
| A job starts while Roblox unpacks a new Studio (F365) | a version without `AppSettings.xml`, its last file, stands behind all others |
| Somebody else's Studio is used or ended | ours run from our own folder. Which number on the link is ours nothing says (F250), so each new one gets twenty harmless questions at once, and again if they were heard: only the asked Studio's own log counts twenty twice (F300) |
| A player that starts on this PC takes away what a game in a Studio has made at run time, and the game stands still for good (F390) | two of Roblox's switches in our copy (`switches`). Since his yes of 26 Dec the owner's own Studio gets them too, after each update anew (`guard`): only from the installed kit, only what is missing in its settings file, only onto exactly what was read (`save::put`), and only a version that has come up here. That is all kit writes there |
| Everybody's link is cut | the link helper is not in the job object, and is ended only when no Studio hangs on it (F254, F266) |
| kit waits for ever behind a helper that sees no Studio (F316), or reads no more | what we send it waits in a thread of its own, so every question has its time limit; a new Studio that is missing on the link 10 s after its sign-in is looked for by a new helper, which all later Studios get, too |
| Somebody's save is overwritten, or a save is half done | `save.rs`: one Windows transaction holds the target, compares it with the job's own copy, writes the new bytes over it and makes `answer.json`: all or nothing. 480 kills beside a second program that saved all the time: nothing gone. Look, then rename lost 11 of his 563 saves; no lock helps, Studio and Rojo do not take ours |
| kit's own parts end up in a saved file | the file is saved before the parts are planted |
| An edit is lost behind a polite "saved" (F114, F115) | a folder is made and destroyed before each save, and the file must have changed when the edits changed something |
| Studio uploads assets to the owner's account by itself (at least 252 in one night, F271, F283) | Studio gets a quiet copy: the maps of every surface are emptied and travel with it as an attribute, and come back into the file before a save (`quiet`, `put_back` in `surfaces.rs`, on raw chunks, so all else stays byte for byte). A surface that names the known pack of its maps stays as it is: Studio is quiet about it (the owner's one open of the big map, 23 Dec: ten surfaces, 60 s, no upload, nothing refused). For a picture, in Edit and in a game, a bare twin of each mesh in view wears the colour image of its empty surface for that moment, and an error over a twin is no word of the game (`wear` in `shot.luau`, F352). Studio's log shows only the refused tries, never the ones that succeed, so a line there is an alarm, not the guard |
| A copy reaches the web or live data | the web switch is off in the copy (F240), saved data is out of reach (F241) |
| An answer about the wrong place or an old try | every line of ours in the log carries a random word of this try; each trip names the number the place got when it opened; a file that is missing (F2), or damaged in its frame, a class or a name (F302), is found by our own reader before Studio sees it |
| The account's name gets into a job's folder | only what games print is copied from Studio's log, never the log itself (F27), and in that the player's name, which is the account's, is `LocalPlayer` |

## What the board reads and writes

The board is a Cloudroom plugin (`board/` in foodcel/kit-rbx-interface). It never talks to the hub: it reads these files, and writes three: a `yes`, a `no`, a `pause`.

- `now.json`, once a second while the hub works, older than 10 s = nobody works:
  `{"at":ms, "pid":1, "exe":"...", "studios":[{"pid":2, "state":"starts|empty|opens|ready|plays|held|closes|ends", "job":812, "part":"3 of 5: click Buy", "since":ms, "gb":1.2, "cpu":0.4, "window":false}], "waiting":[{"job":813, "why":"needs 1.3 GB, 0.4 to give"}], "trouble":[{"what":"login|link|studio|uploads|disk|roblox", "say":"one sentence", "since":ms}]}`
- `days/2026-12-23.jsonl`, one line for each finished job:
  `{"job":812, "chat":"thr_...", "cwd":"C:/Repos/X", "title":"...", "place":"Town.rbxl", "size":5123456, "verdict":"OK|FAIL|BROKEN|STOPPED", "why":"...", "sent":ms, "began":ms, "ended":ms, "tries":1, "gb":1.3, "world":"file|edit|game|window|direct", "players":1, "saved":"path", "published":123456, "draft":true, "version":41, "picture":"door.jpg"}`
- `jobs/812/call.json` for the title and chat of a job that runs or waits; `jobs/812/asks`: `{"what":"publish|draft|cloud", "place":123456, "say":"...", "file":"fingerprint"}`.
- `draft` is there only when `published` was saved at that place and is not live.
- It writes `jobs/812/yes` or `jobs/812/no` (the owner's answer, counts once; in it stands the fingerprint out of `asks`, so it is for exactly that file) and `pause`, empty (no new job starts, running ones end, empty Studios go).

## Known and left

Found by the reviews, judged, and left on purpose: rare, harmless or not worth their lines. Each may come back when it hurts.

- Something the game prints can look like a line of Studio's log, and a job's code can destroy or imitate our scripts. The job harms only its own answer.
- A loop without a wait at the very start of a server part ends with the whole chain of calls, kit's own included (F327): the job fails there with the reason, also behind `try`. Starting each part in a chain of its own (`task.defer`) would cost every part a frame.
- `settings()` and `UserSettings()` are the owner's own (F227), so the agent's code does not get them. A game's own scripts still can change what a player's settings hold, as when the owner plays the game himself.
- A question to the owner leaves no mark in `line/`, so the call that waits for that job says so with its next look, within a second; so does a call whose answer is there while another program holds the job's file in `line/` open and it can not go. On a folder that Windows says it watches and does not (some network drives), every job and every answer may come a second late.
- Every start of a Studio with a window leaves one handle open; while a Studio starts, the folder of logs is read ten times a second.
- A Studio with a window writes our copy into the owner's list of recent files, one without never. kit deletes the copy, and Studio drops the line when it writes that list again.
- `size=390x844` stands upright only if the game allows it (`StarterGui.ScreenOrientation`); else Roblox turns the screen, and the picture's own size in the answer says so.
- A game that asks `GetGuiObjectsAtPosition` by itself gets Studio's list, and without a window that forgets what has moved (F315). Only kit's own looks and clicks make it true first.
- For the few seconds in which kit gives a phone its screen, Studio remembers for all Studios of this user that a phone lies on its side. A kill in just that moment leaves it so, and what the owner sets in it is put back (F314). The phone's weak picture, which Studio would write into the owner's own settings, is switched off in our copy (F342). The first of them in a hub looks for the density of the screen: here at once, on a PC with another screen for up to a minute. Is that PC full, it may miss it, and the job is tried again.
- An aimed picture holds all menus off, for a second at most. One that the game closes in just that moment (a loading screen, say) is on again afterwards: a menu that is off already says nothing when it is switched off.
- The owner's yes is a file in the job's folder. It stops a mistake, not an agent that wants to cheat: all of them run as the same Windows user.
- The same call sent again while its answer is unread copies the place (or builds the project) before it finds its old job.
- Half a line in `days/` after a kill in the middle of it takes the next line with it. A power cut may take files that Windows had not yet written: their length is there, their bytes are zeros (F348). A waiting job that lost its files that way ends as BROKEN "send it again", and the same call then makes a new job (`look` in `hub.rs`). What a later kit would go on with (`played.json`, and the saved file it names) is flushed first, as `once` is. A file that begins or ends with zeros is never saved over a place (`finish.rs`) and never used for a later job (`copies/`, `built/`; kit's own copy of its program is compared): `emptied` in `folder.rs`. `days/` is flushed, too, and the save goes through Windows' own journal.
- After a refused save kit looks for the job that wrote the file among the last 1,000 numbers only.
- The link helper could end in the millisecond in which the owner's own Studio connects to it.
- When Roblox's own limit is reached (429), each job waits for itself.
- A surface with maps that an agent's own edit part makes is shown to Studio. Whether Studio uploads a pack of it at once nobody has measured, and nobody tries it before the owner has said on which account a new pack may land. No switch of Roblox's stops it: `FFlagTexturePackUploadUnpublished` speaks of the uploaded file (a draft), not of the place.
- An `.rbxlx` (XML) with such surfaces can be played, not saved: the answer says "save it as .rbxl once".
- `pull`: a map somebody cleared on purpose comes back; a package that updates itself on opening can bring its maps along; a stale copy of a place looks fresh, so the answer names every file it changed, and the old texts stay in the job's folder.
- 16 damaged bytes in the plain numbers of a property open with wrong numbers, in Studio and here (F302).

Ideas for later, each measured once: a game that already runs when the next call comes; two starts at once while the login is young; Roblox's own menus left out of a game that surely does not use them (nearly half of the processor time of a small game job, F311).

## Open, being measured now

- Where does it stop: how many Studios, and is it memory, processor or the one link? (`lab/fit`)
- What sets off Roblox's refusals of the assistant service, and can a place be used before that call has ended? (`lab/short`)
- Everything together under random kills, with real Studios, at night. (`lab/lost/night.py`)
