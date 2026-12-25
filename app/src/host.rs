//! What the page may ask for. It reads kit's folder, and writes there only the owner's own clicks: a yes or a no, the pause.
use serde_json::{Value, json};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

type Answer = Result<Value, String>;
fn say(e: impl ToString) -> String {
    e.to_string()
}

/// kit's own folder, found as kit finds it (src/folder.rs).
pub fn home() -> Result<PathBuf, String> {
    let set = |name| std::env::var_os(name).filter(|d| !d.is_empty()).map(PathBuf::from);
    set("KIT_HOME")
        .or_else(|| Some(set("LOCALAPPDATA")?.join("kit-jobs")))
        .ok_or("neither KIT_HOME nor LOCALAPPDATA is set".into())
}

pub fn answer(home: &Path, q: &Value) -> Answer {
    let text = |k: &str| q[k].as_str().ok_or(format!("no {k}"));
    let path = |k: &str| inside(home, text(k)?);
    let mine = |k: &str| {
        if may_write(text(k)?) {
            path(k)
        } else {
            Err("the page writes only a yes, a no and the pause".to_string())
        }
    };
    match text("what")? {
        "list" => {
            let all = fs::read_dir(path("path")?).map_err(say)?.flatten();
            Ok(all.map(|f| f.file_name().to_string_lossy().into_owned()).collect())
        }
        "stat" => Ok(json!({ "size": fs::metadata(path("path")?).map_err(say)?.len() })),
        "read" => {
            let (from, most) =
                (q["from"].as_u64().ok_or("no from")?, q["most"].as_u64().ok_or("no most")?);
            let (mut file, mut out) = (File::open(path("path")?).map_err(say)?, vec![]);
            file.seek(SeekFrom::Start(from)).map_err(say)?;
            file.take(most).read_to_end(&mut out).map_err(say)?;
            Ok(base64(&out).into())
        }
        "picture" => {
            let name = text("path")?;
            // A job may put its pictures anywhere on this PC, never on another one: Windows would send that one a sign-in.
            let file = if name.as_bytes().get(1) == Some(&b':') {
                PathBuf::from(name)
            } else {
                path("path")?
            };
            let kind = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
            if !["jpg", "jpeg", "png"].contains(&&*kind) {
                return Err("no picture".into());
            }
            // Its first bytes and its size say the same as its name, or the page gets nothing of it.
            let (mut file, mut out) = (File::open(file).map_err(say)?, vec![]);
            file.by_ref().take(3).read_to_end(&mut out).map_err(say)?;
            let real = out == [0xff, 0xd8, 0xff] || out == *b"\x89PN";
            if !real || file.metadata().map_err(say)?.len() > 40 << 20 {
                return Err("no picture".into());
            }
            file.read_to_end(&mut out).map_err(say)?;
            Ok(base64(&out).into())
        }
        "write" => {
            // An answer is a new file or none: core.ts has the reason. The pause may be there already.
            let (path, new) = (mine("path")?, text("path")? != "pause");
            let file =
                File::options().write(true).create(true).truncate(!new).create_new(new).open(path);
            file.and_then(|mut f| f.write_all(text("text")?.as_bytes()))
                .map(|()| Value::Null)
                .map_err(say)
        }
        "link" => fs::hard_link(mine("path")?, mine("to")?).map(|()| Value::Null).map_err(say),
        "rm" => match fs::remove_file(mine("path")?) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(say(e)),
            _ => Ok(Value::Null),
        },
        "pc" => pc(),
        "chat" => {
            let id = text("chat")?;
            if !id
                .strip_prefix("thr_")
                .is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_alphanumeric()))
            {
                return Err("no chat's number".into());
            }
            let read = |args: &[&str]| -> Answer {
                serde_json::from_str(&run("room-cli.cmd", args)?).map_err(say)
            };
            let chat = read(&["thread", "show", id, "--json"])?;
            // A chat without a list is a chat all the same.
            let todos =
                read(&["composer", "todos", "get", "--thread", id, "--json"]).unwrap_or_default();
            Ok(
                json!({ "title": chat["thread"]["title"], "project": chat["thread"]["projectId"], "todos": todos["todos"].as_array().cloned().unwrap_or_default() }),
            )
        }
        "projects" => {
            let all: Value =
                serde_json::from_str(&run("room-cli.cmd", &["project", "list", "--json"])?)
                    .map_err(say)?;
            let named = |p: &Value| Some((p["id"].as_str()?.to_owned(), p["name"].clone()));
            Ok(Value::Object(all.as_array().into_iter().flatten().filter_map(named).collect()))
        }
        "stop" => {
            // By the very program that runs the jobs: another kit on this PC may keep another folder.
            let now: Value = serde_json::from_slice(&fs::read(home.join("now.json")).map_err(say)?)
                .map_err(say)?;
            let kit = now["exe"]
                .as_str()
                .filter(|p| Path::new(p).is_absolute())
                .ok_or("kit does not run")?;
            run(kit, &["stop", &format!("j{}", q["job"].as_u64().ok_or("no job")?)])
                .map(Value::from)
        }
        other => Err(format!("the window does not know {other:?}")),
    }
}

/// A path in kit's folder and nowhere else. The hub's token is nobody's to read; "token." and "token " are the same file to Windows.
fn inside(home: &Path, path: &str) -> Result<PathBuf, String> {
    let fine = Path::new(path).components().all(|c| match c {
        Component::Normal(name) => {
            let name = name.to_string_lossy();
            !name.contains(':') && !name.trim_end_matches(['.', ' ']).eq_ignore_ascii_case("token")
        }
        _ => false,
    });
    if fine { Ok(home.join(path)) } else { Err(format!("not in kit's folder: {path}")) }
}

/// `pause`, or in a job's folder `yes`, `no` and the file that becomes one of them.
fn may_write(path: &str) -> bool {
    let job = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    match *path.split('/').collect::<Vec<_>>() {
        ["pause"] => true,
        ["jobs", n, "yes" | "no" | "answer.part"] => job(n),
        _ => false,
    }
}

/// A program without a window of its own: what it printed, or what it complained about.
fn run(program: &str, args: &[&str]) -> Result<String, String> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if out.status.success() {
        return Ok(text(&out.stdout));
    }
    let said = [text(&out.stderr), text(&out.stdout)].into_iter().find(|t| !t.is_empty());
    Err(said.unwrap_or(format!("{program} failed")))
}

/// Memory in GB, and the processors' time since the start of Windows: two of them make a share.
fn pc() -> Answer {
    let mut m =
        MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let [mut idle, mut kernel, mut user] = [FILETIME::default(); 3];
    unsafe {
        GlobalMemoryStatusEx(&mut m).map_err(say)?;
        GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).map_err(say)?;
    }
    let (gb, ticks) = (
        |b: u64| b as f64 / (1u64 << 30) as f64,
        |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime),
    );
    let all = ticks(kernel) + ticks(user); // the kernel's time holds the idle time
    let cores = std::thread::available_parallelism().map_err(say)?.get();
    Ok(
        json!({ "total": gb(m.ullTotalPhys), "free": gb(m.ullAvailPhys), "busy": all - ticks(idle), "all": all, "cores": cores }),
    )
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let n = three.iter().fold(0, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - three.len()));
        for i in 0..4 {
            out.push(if i <= three.len() {
                ABC[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_in_kits_folder() {
        let home = Path::new("C:/home");
        for good in
            ["now.json", "jobs/812/1-shot.jpg", "days/2026-12-24.jsonl", "jobs/812/tokens.txt"]
        {
            assert!(inside(home, good).is_ok(), "{good}");
        }
        for bad in [
            "token",
            "TOKEN",
            "token.",
            "token ",
            "token::$DATA",
            "jobs/../token",
            "../x",
            "/x",
            "C:/x",
            "C:x",
            "//pc/x",
            r"\\?\C:\x",
            "jobs/../../x",
        ] {
            assert!(inside(home, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn writes_only_his_own_clicks() {
        let home = std::env::temp_dir().join(format!("studio-kit-test-{}", std::process::id()));
        fs::create_dir_all(home.join("jobs/7")).unwrap();
        fs::write(home.join("now.json"), "{}").unwrap();
        let ask = |q: Value| answer(&home, &q);
        for bad in [
            "now.json",
            "jobs/7/answer.json",
            "jobs/x/yes",
            "jobs//yes",
            "jobs/7/yes/x",
            "line/7",
            r"jobs\7\yes",
            "jobs/7/../../now.json",
        ] {
            assert!(ask(json!({ "what": "write", "path": bad, "text": "x" })).is_err(), "{bad}");
            assert!(ask(json!({ "what": "rm", "path": bad })).is_err(), "{bad}");
        }
        assert!(ask(json!({ "what": "link", "path": "now.json", "to": "jobs/7/yes" })).is_err());
        // Two at once: the second one does not even begin. The pause may be set twice.
        ask(json!({ "what": "write", "path": "jobs/7/answer.part", "text": "x" })).unwrap();
        assert!(
            ask(json!({ "what": "write", "path": "jobs/7/answer.part", "text": "y" })).is_err()
        );
        ask(json!({ "what": "rm", "path": "jobs/7/answer.part" })).unwrap();
        for _ in 0..2 {
            ask(json!({ "what": "write", "path": "pause", "text": "" })).unwrap();
        }
        // A yes, as board/core.ts writes it; the second one never lands on the first.
        ask(json!({ "what": "write", "path": "jobs/7/answer.part", "text": "a41f" })).unwrap();
        ask(json!({ "what": "link", "path": "jobs/7/answer.part", "to": "jobs/7/yes" })).unwrap();
        assert!(
            ask(json!({ "what": "link", "path": "jobs/7/answer.part", "to": "jobs/7/yes" }))
                .is_err()
        );
        ask(json!({ "what": "rm", "path": "jobs/7/answer.part" })).unwrap();
        ask(json!({ "what": "rm", "path": "jobs/7/answer.part" })).unwrap();
        assert_eq!(
            ask(json!({ "what": "read", "path": "jobs/7/yes", "from": 1, "most": 2 })).unwrap(),
            base64(b"41")
        );
        assert_eq!(ask(json!({ "what": "list", "path": "jobs/7" })).unwrap(), json!(["yes"]));
        assert_eq!(fs::read_to_string(home.join("now.json")).unwrap(), "{}");
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn asks_only_for_chats_and_pictures() {
        let ask = |q: Value| answer(Path::new("C:/home"), &q);
        for id in ["thr_", "thr_a&calc", "x", "thr_a b", "--help"] {
            assert_eq!(
                ask(json!({ "what": "chat", "chat": id })),
                Err("no chat's number".into()),
                "{id}"
            );
        }
        for path in ["C:/x/secrets.env", "//pc/share/a.jpg", r"\\pc\share\a.jpg", "../a.jpg"] {
            assert!(
                ask(json!({ "what": "picture", "path": path }))
                    .is_err_and(|e| e == "no picture" || e.starts_with("not in")),
                "{path}"
            );
        }
    }

    #[test]
    fn base64_as_the_page_reads_it() {
        for (plain, coded) in
            [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg==")]
        {
            assert_eq!(base64(plain.as_bytes()), coded);
        }
        assert_eq!(base64(&[0xfb, 0xff, 0xfe]), "+//+");
    }
}
