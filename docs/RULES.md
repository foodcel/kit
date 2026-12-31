# How code is written here

The owner wants a stranger to understand all of it in one evening, and the fastest version right away.

1. **The quickest step is the one that is gone.** Before you write a part, ask what would have to be true for it not to exist. The shortest code that is right wins: no option, setting, trait, wrapper or "for later" that nobody asked for.
2. **One file, one job.** Its name says which, its line in `DESIGN.md` says who calls it and the one idea behind it. A function that needs a second read is two functions, or a better name.
3. **Find the lowest time first.** What does Studio or the disk itself need, what is only waiting? Build for that number, time the part the moment it runs, and write the number into the commit message when it decided something.
4. **Errors are `Result<_, String>`** (a small enum only where the caller has to tell them apart) with a sentence an agent can act on: what is wrong, where, what is there instead. Never a word that could be read as "done" when it was not.
5. **What guards the login, somebody's work or the truth has a test** that turns red when the guard is taken out. Show that once. Other code gets the few tests that find real mistakes. No test of what the compiler proves.
6. **No comments in code** (owner, 31 Dec 2026), no `///` docs either: better names, smaller functions. A fact somebody paid for stands in `FACTS.md`, and the test that guards it carries the number in its name (`f114_...`). Old comments go with the function you change, once their fact is in `FACTS.md`. Only what a tool reads stays, like `#![allow]` or `--@`.
7. **kit is a Windows program, and only `win.rs` calls Windows.**
8. No new library without the lead. `cargo fmt`, `cargo clippy -- -D warnings`, all tests in under 10 s.
9. Never in git: keys, tokens, the account name, somebody's map, e-mail addresses.
