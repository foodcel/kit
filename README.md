# kit

Many AI agents use Roblox Studio on one Windows PC, all at once. An agent sends its questions, kit answers. Nobody opens, books, cleans, closes or waits for a Studio.

```
kit do Town.rbxl <<'EOF'
--@ job does the laser open the door?
--@ server
workspace.Laser.Enabled = true
--@ server until workspace.Door.Open.Value max=20s
--@ shot of=Workspace.Door
EOF
```

`PAGE.md` is all an agent ever reads of it. `kit` alone prints it, and the tree of the one place file that lies there (never building a project folder).

## Set it up on a PC

1. Windows 11, and Roblox Studio, opened once and signed in.
2. `cargo install --path .` (Rust from rustup.rs, Node 22.18 or newer).
3. `kit do blank '--@ shot to=hello.png'` makes a picture of an empty place. The first call ever takes about 15 seconds: kit makes its own copy of Studio's folder and starts a Studio. The next ones take seconds.
4. A shortcut to `kit.exe` is the icon of studio kit, the owner's window: what every agent does in Studio, live, the pictures, the errors, his yes or no. `kit window` opens the same one. (Before Windows 11 24H2 the shortcut needs that word too, and a black box comes along.)

A project folder needs Rojo from Rokit, in the version the project names. There is nothing to configure, only `publish` and `cloud` need a Roblox key: the file `key` in kit's folder (`cloud.rs`). `KIT_HOME` gives kit another folder of its own (the usual one is `%LOCALAPPDATA%/kit-jobs`), and so a second kit beside the first: that is how it is tested.

## How it works, in five lines

A job is a folder. The call makes it and copies the place into it; a program in the background (the hub) gives it to a Studio without a window; the job's code travels inside the copy, and its values come back through Studio's log; the answer lies in the folder. Studio dead? The same job goes to another one. The tool dead? The next call starts it again, and it looks into the folders. `docs/DESIGN.md` has the rest, and what must never happen.

## Read the code in one evening

In this order; each file says in its first lines what it does and the one idea behind it.

| File | |
|---|---|
| `job.rs` | an agent's text becomes jobs and parts, or `BAD` |
| `folder.rs` | the job's folder: made once, answered once |
| `main.rs` | the commands: make the folders, wait, print |
| `hub.rs`, `line.rs` | who gets the next Studio, and is there room for one more |
| `studio.rs`, `link.rs`, `log.rs` | one Studio: start, open, close, end; how kit talks to it and reads its log |
| `play.rs`, `play.luau` | one job in one Studio |
| `shot.rs`, `shot.luau`, `input.luau` | pictures; clicks, keys, text |
| `finish.rs`, `save.rs` | the end of a job: files go to their places, all or nothing |
| `place.rs`, `pull.rs`, `tree.rs`, `surfaces.rs` | place files and projects, without Studio |
| `window.rs` | the few jobs that need a window: a phone's screen, more players |
| `cloud.rs` | publish, code on Roblox's servers, only after the owner's yes |
| `answer.rs`, `win.rs` | the text an agent reads; every call to Windows |
| `app/` | the owner's window, a part of the same program: begin with `app/src/lib.rs` |

## Work on it

- To try a change: `cargo build`, 2 s after a changed line, in `app/` too. The program that gets installed (`--release`) takes a minute: only for installing and for measuring time.
- `cargo test --workspace` (tool and window) needs no Studio and ends in seconds. `docs/RULES.md` says how code is written here.
- `docs/FACTS.md`: what it cost days to find out. `F114` in a comment means fact 114.
- A try with a real Studio starts only through `lab/turn.py`, so all tries together leave memory for others. `lab/README.md` says how; `lab/HANDS-OFF.md` says what nobody may touch.
- `proof/` kills kit and its Studios at random and counts what is lost. `docs/EXAM.md` has forty real jobs.
- `board/` is a page for Cloudroom: who does what, memory and processor live, errors, and the owner's yes or no.
- `docs/SWITCH.md`: what changes on the day kit takes the place of the tool before it.
- A tested repair goes in without asking (the owner, 25 Dec 2026), and he hears of it afterwards. Tested means: all of `cargo test`, the closing checks with real
  Studios, one other reader for whatever decides who gets a Studio or writes a file, then one look at real jobs with the installed program. The version before stays
  beside it. Whatever changes what an agent may do, or what reaches the web, is still his to decide.
