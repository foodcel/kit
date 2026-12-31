# For agents

**You want to use kit?** Run `kit` and read the page it prints (`PAGE.md`). Nothing below is for you.

**You want to change kit?** Read on.

- `cargo build` takes seconds after a changed line. `cargo test` needs no Studio. Both must pass, with `cargo fmt` and `cargo clippy -- -D warnings`.
- `docs/RULES.md`: how code is written here. `docs/DESIGN.md`: how it works, and what must never happen. `docs/FACTS.md`: what it cost days to find out about Studio; `F114` in a test's name or an old comment means fact 114.
- The page an agent reads is `PAGE.md`. A change to what kit does changes that page in the same pull request, and keeps it short.
- `KIT_HOME=<empty folder>` runs your build beside an installed kit.
- A try with a real Studio goes through `lab/turn.py`, so that all tries together leave memory for others (`lab/README.md`, `lab/HANDS-OFF.md`). `proof/` kills kit and its Studios at random and counts what is lost.
- Never in git: keys, account names, somebody's map.

## How it works, in five lines

A job is a folder. The call makes it and copies the place into it; a program in the background (the hub) gives it to a Studio without a window; the job's code travels inside the copy, and its values come back through Studio's log; the answer lies in the folder. Studio dead? The same job goes to another one. The tool dead? The next call starts it again, and it looks into the folders.

## The code, in the order to read it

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

What the window reads and writes is in `docs/DESIGN.md`, "What the board reads and writes". The window itself: https://github.com/foodcel/kit-rbx-interface

## A release

Set the version in `Cargo.toml` and `icon/kit.rc`, write `RELEASE.md`, merge, then push a tag like `v1.0.1`. GitHub builds it and makes the release.
