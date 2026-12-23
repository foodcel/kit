//! kit: jobs in Roblox Studio for many agents at once. What an agent sees of it is PAGE.md, and nothing else.

#![allow(dead_code)] // until the hub uses all of it

mod answer;
mod cloud;
mod folder;
mod job;
mod line;
mod link;
mod log;
mod paint;
mod picture;
mod place;
mod play;
mod pull;
mod save;
mod shot;
mod studio;
mod win;

use serde_json::json;

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let [hidden, op, paths @ ..] = &args[..]
        && hidden == "_file"
    {
        let paths: Vec<_> = paths.iter().map(std::path::Path::new).collect();
        let op = op.to_string_lossy();
        let result = match (&*op, &paths[..]) {
            ("build", [project, out]) => folder::Home::open()
                .and_then(|home| pull::build(&home, project, out))
                .map(|notes| json!(notes)),
            ("pull", [project, place, job]) => folder::Home::open()
                .and_then(|home| pull::pull(&home, project, place, job))
                .map(|p| {
                    let writes = p.writes.iter().map(|w| json!([w.to, w.old, w.new]));
                    json!({ "writes": writes.collect::<Vec<_>>(), "emptied": p.emptied, "left": p.left, "notes": p.notes })
                }),
            _ => place::answer(&op, &paths),
        };
        let answer = match result {
            Ok(ok) => json!({ "ok": ok }),
            Err(error) => json!({ "error": error }),
        };
        return println!("{answer}");
    }
    print!("{}", include_str!("../PAGE.md"));
}
