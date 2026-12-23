# How kit works

Draft 1, 23 Dec 2026, by the lead, to be attacked. `F12` = fact 12 in `FACTS.md`. What an agent sees is `../PAGE.md`.

## The idea in six lines

1. **A job is a folder.** The call makes it, the hub plays it, the answer lies in it. No pipe, no port, no database, no state file: whoever wants to know what happened opens the folder.
2. **A Studio belongs to nobody.** It runs without a window, takes a fresh copy of one place after the other, and throws each away (F222, F234).
3. **The job travels inside the place.** One trip carries all `edit` parts and plants the `server` and `client` parts as scripts. The game plays them by itself and writes the values into Studio's log, where kit reads them 20 to 40 ms later. No asking, no polling, no second trip.
4. **Nothing leaves the copy until the whole job has passed.** So when Studio fails, kit throws it away and plays the job again, and nobody notices.
5. **The answer goes out first,** then the place is closed, then the next one is opened, so it lies ready while the agent still thinks.
6. **As many Studios as memory and processor carry,** one more for each job that waits. No fixed number.

## The life of a job

```
kit do Town.rbxl job.luau
  the call   reads the job (job.rs). Wrong: BAD, at once, nothing else happens.
             copies the place, or builds the project, into  jobs/812/  and writes down the file's stamp
             puts an empty file  line/812 : from this moment the job can not get lost
             starts the hub if none runs, then waits until  jobs/812/answer.json  is there
  the hub    sees line/812, gives it to a Studio (line.rs)
  a Studio   opens a copy of the copy, runs the edits, plants the parts, starts the game, reads the log (play.rs)
             all parts passed: the saved file goes to its place (save.rs)
             writes answer.json, takes line/812 away
             only then: closes the place, opens the next
```
- **Hub dead?** Windows ends its Studios with it. The waiting call sees that nobody holds `hub.lock`, starts a new hub, and that one finds `line/812` still there and plays the job again. There is no other recovery, except for an open save.
- **Studio dead, hung, or talking nonsense?** End it, take another, play again, three times at most. Then `BROKEN`, and the files are as before.
- **The call dead?** The job goes on. The same call sent again (same chat, text and place, answer not yet read) waits for the job that is there.
- **`kit wait`, `list`, `stop`, the board:** they read these folders. `stop` puts a file into one.

## The files

| File | Does | Lines, a guess |
|---|---|---|
| `main.rs` | the commands; making the folder, waiting, printing | 350 |
| `job.rs` | text to jobs and parts; everything that can be `BAD` | 400 |
| `hub.rs` | one thread for each Studio, and one that decides how many there are | 350 |
| `line.rs` | who gets what next, is there room: plain functions, tested with thousands of made-up days | 200 |
| `studio.rs` | one Studio: start under the PC's lock, find its number, open, close, end | 450 |
| `link.rs` | talks to Studio's own link, `StudioMCP.exe` | 200 |
| `log.rs` | reads Studio's log: signed in, place open, prints, errors, our values | 200 |
| `play.rs`, `play.luau` | plays one job in one Studio | 600 + 400 |
| `save.rs` | the new file goes to its place, never over somebody else's work | 250 |
| `shot.rs` | pictures: aim, wait until drawn, shrink, one sheet | 200 |
| `window.rs` | the few jobs that need a window: true light, a phone's screen, more players | 450 |
| `place.rs`, `pull.rs` | place files and projects, without Studio | 600 |
| `cloud.rs` | publish, code on Roblox's servers | 350 |
| `test.rs` | the specs of a project | 200 |
| `win.rs` | every call to Windows | 450 |
| **all** | | **about 5,600** (old: 33,364) |

## What decides the speed

| Step | Lowest time (measured on real Studios) | How kit gets there |
|---|---|---|
| start a Studio | 2.0 to 3.3 s, 4 core-s | rarely: one takes a hundred places |
| open a small place | about 1.0 s | behind the last answer: the place used last lies ready as a fresh copy |
| open a 19 MB map | 1.1 to 2.7 s | the same |
| edit and read | 0.02 to 0.05 s | one trip for all parts |
| start a game, first value | 2.2 s through the log (3.0 through the link, 3.9 when Studio says "started") | parts lie in the place before the game starts |
| close | 0.5 to 1.2 s; a 19 MB map 0.5 s when it was saved first, else 5 to 13 | after the answer |
| an open place, an idle game | 9 % of a core at 60 frames a second, 18 % at 240 | our own copy of Studio's folder with Roblox's own switch file |

## What must never happen, and what stops it

| | |
|---|---|
| Two Studios renew the shared login at once, the whole PC is signed out | one start at a time on the PC, the next only when every young Studio has signed in; an end never in the middle of a sign-in (F20 to F24) |
| Somebody else's Studio is used or ended | ours run from our own copy of Studio's folder: what runs from there is ours, nothing else is. A new number on the link's list is ours only if it is the only new empty one and our process the only new one on the link's port (F250, F251) |
| Somebody's save is overwritten | `save.rs`: the file's stamp from the call must still fit; what goes out of the way stays in the job's folder for three days |
| An edit is lost behind a polite "saved" (F114, F115) | make and destroy a folder before each save; the saved file is compared with what the place held |
| Studio uploads things by itself | switched off in our copy (`lab/fit/flags.py`) |
| A copy reaches the web or live data | the web switch is off in the copy (F240), saved data is out of reach (F241) |
| An answer about the wrong place or an old try | the first line each game writes carries the job's number and try |

## Open, being measured now

- Where does it stop: how many Studios, and is it memory, processor or the one link? (`lab/fit`)
- The shortest road for each kind of job. (`lab/short`)
- Save, kill, link helper: the smallest rules under which nothing gets lost. (`lab/lost`)
- Do parts planted as scripts see the game's own modules, and can the link plant one while the game runs (for `keep`)? (`lab/whose.py`)
