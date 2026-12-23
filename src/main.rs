//! kit: jobs in Roblox Studio for many agents at once. What an agent sees of it is PAGE.md, and nothing else.

mod place;
mod pull;

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let [hidden, op, paths @ ..] = &args[..]
        && hidden == "_file"
    {
        let paths: Vec<_> = paths.iter().map(std::path::Path::new).collect();
        let op = op.to_string_lossy();
        let result = match (&*op, &paths[..]) {
            ("build", [project, out]) => {
                pull::build(project, out).map(|notes| serde_json::json!(notes))
            }
            ("pull" | "pull-dry", [project, place, job]) => {
                pull::pull(project, place, job, op == "pull-dry").map(
                    |p| serde_json::json!({ "files": p.files, "left": p.left, "notes": p.notes }),
                )
            }
            _ => place::answer(&op, &paths),
        };
        let answer = match result {
            Ok(ok) => serde_json::json!({ "ok": ok }),
            Err(error) => serde_json::json!({ "error": error }),
        };
        return println!("{answer}");
    }
    print!("{}", include_str!("../PAGE.md"));
}
