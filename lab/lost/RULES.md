# How nothing gets lost: the rules

The one idea: **a job is a folder, and nothing leaves it before the job has passed.** So whatever dies, there is one road: play it again in a fresh copy.
The names in brackets are those of `lab/crash.py`, which plays them with a trouble at every step: with all of them it finds nothing, without any one of them it finds the damage.

## The rules, and why each one is there

| Rule | Why |
|---|---|
| A job counts from one move on: its file in `line/`, made when its folder is whole (promise) | a call that dies halfway leaves nothing that somebody could play |
| Off the line only when `answer.json` lies there (line) | a hub that dies in between would forget the job |
| The same call finds the job whose answer nobody has read, and puts it into the line again (same) | a shell dies, the agent repeats itself: its edit would go in twice |
| An answer that was printed gives the key back (read); a call takes only the key of its own job (own key) | the same call sent on purpose is a new job; a slow twin must not open the door for a double |
| A call that had begun before that moment is no new wish: it gets the same answer (`folder.rs`, a unit test; not in crash.py) | it was still copying its place while the first one printed: 11 of 35 edits went in twice |
| Found again, but the place is neither as the job saw it nor as it left it: line 1 says so (older, left) | else the agent reads OK for a file it has repaired since |
| A save goes only onto the bytes of the job's own copy (copy, look) | somebody has saved there meanwhile: FAIL, and both versions are kept |
| New file, answer and end of the job are one move, a Windows transaction (one move) | after a kill nobody has to guess whether the save went in |
| The first answer stands (first) | `kit stop` and a save may come at the same moment: one of them has happened, never both |
| One letter in `tries` before each beginning, three at most (letter) | a job that kills the tool would do it for ever |
| Each beginning has a fresh copy of the untouched copy (fresh) | the half edit of a dead try would go in twice |
| `once` is written before anything that leaves the copy: web, publish, cloud; found without an answer it is not repeated (once) | these can not be taken back, so BROKEN says what may have gone out |
| What was played is written down before the job goes on without a Studio, and what went out behind each part: `played.json` (note) | the owner's yes may take days; the hub may be another one by then |
| `kit stop` makes its mark first and looks for `once` then; a job looks for that mark after it has made its own (stop) | one of the two always sees the other, so "stopped" is never said while something still leaves |
| One hub for each home, by a lock that Windows opens when it dies (lock) | two would play the same job |
| A job that goes on with another saves onto what THAT job left (goes on) | its own save would else look like a stranger's |
| What goes live waits for the owner's yes; the yes names the file and counts once (asks, print) | a late click on an old question must not send another file |
| A file that is there but can not be read counts as there | "I can not see it" is not "it has not happened" |

## On the disk / then

| The next hub finds | It does |
|---|---|
| `line/812` and `answer.json` | takes the line away: file and answer were one move, so a save is in |
| `played.json` | goes on behind the last part noted there, without a Studio |
| `once`, no answer | BROKEN, with what may have gone out |
| three letters in `tries` | BROKEN, with what the three tries died of |
| none of these | plays it, in a fresh copy |
| a folder without a line and without an answer | its call died before the promise: nobody was told anything; goes after three days |
| a key in `same/` whose job is gone, or half a key | takes it away, under one small lock, only if it is still the same bytes |

## Something dies: how kit knows, and how fast

| Who | Known by | Then |
|---|---|---|
| Studio | its process number: 0.1 s | another Studio plays the job again |
| Studio hangs | a part is over its time (`max=`): the part fails, and kit asks whether Studio still answers. If not, it is ended | another Studio plays the next job |
| the link's helper | its pipe closes: at once | the next Studio starts a new one; the Studios of the old one end with their next trip |
| the hub | `hub.lock` is free: every waiting call looks once a second | that call starts a new one |
| the call | nobody needs to know | the same call again finds its job |

A Studio that is signing in is never ended (the login of the whole PC hangs on it): it stands aside until its line is in the log or 15 minutes are over. "End with me" is set only after the sign-in. The link's helper holds the writing end of its own input, so it outlives a killed hub, and is ended only when no Studio at all is there.

## Thrown away, and what made it needless

| Rule | Needless because |
|---|---|
| Each part leaves a mark in the open place, so a lost call can be asked again (it worked, and cost no time) | parts travel inside the place and answer through Studio's log; every trip goes once, and trouble means a new copy |
| An event file with one writer; its half lines, its compaction | the folders say it: 7 names in a job's folder, each made once |
| `answer.part` and the question "had the save happened?" | the transaction: 480 kills beside a second program that saved all the time, nothing gone. Look, then rename: 11 of his 563 saves gone |
| `leave`: a newer kit asks the hub to go | the hub looks at its exe once a second |
| A queue of files for the owner's yes, "the newest replaces the older", moving `ask/` to `sent/` | publishing is a part of its job, with its own `once` and `played.json` |
| Asking for the same trip again with the same text | no trip is ever repeated |
| Two equal calls at one moment share one play by design of the hub | the key in `same/` does it already |

## How it was attacked

- `../crash.py`: every pair of troubles at every step of 13 kinds of jobs, then random runs with three to six; `teeth` leaves out one rule after the other.
- `calls.py`: the real calls and the real hub with a stand-in for Studio (`stub.sh`), calls and hubs killed at random, counted from the files.
- `night.py`: the same with real Studios, which are killed, too; counted from the files, Studio's own logs and a small web server.
- `maps.luau`: do the maps of surfaces come back as they were? `plain.py`, `save.py`, `move.py`: what the save costs and what the plain way loses. `kill.py`, `leave.py`: what dying looks like.

## What stays open

A twin that begins after the first one's answer was read is a new job: nobody can tell it from a second wish. The five known limits stand in `docs/DESIGN.md`, "Known and left".
