#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]
#[cfg(windows)]
mod aloud;
#[allow(dead_code)] // until every part uses it
mod data;
mod line;
#[allow(dead_code)] // until every part uses it
mod op;
#[allow(dead_code)] // `port`, `origin` and `https` are for whoever shows them
mod phone;
mod pick;
#[allow(dead_code)] // until the window shows it
mod town;
mod view;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    use std::ffi::OsString;
    use std::path::PathBuf;
    let flag = |name: &str| std::env::args_os().skip_while(|a| a != name).nth(1);
    let text = |name: &str| flag(name).map(|v| v.to_string_lossy().into_owned());
    let set = |name: &str| std::env::var_os(name).filter(|d| !d.is_empty()).map(PathBuf::from);
    // As kit itself finds it (src/folder.rs).
    let home = flag("--home")
        .map(PathBuf::from)
        .or_else(|| set("KIT_HOME"))
        .or_else(|| Some(set("LOCALAPPDATA")?.join("kit-jobs")));

    if let Some(file) = flag("--shot") {
        let done = (|| {
            let number = |t: &str| t.parse::<f32>().ok().filter(|n| *n > 0.0 && *n <= 10_000.0);
            let size = match text("--size") {
                Some(t) => t.split_once('x').and_then(|(w, h)| Some((number(w)?, number(h)?))),
                None => Some(win::SIZE),
            };
            let scale = text("--scale").map_or(Some(1.5), |t| number(&t));
            let (Some(size), Some(scale)) = (size, scale) else {
                return Err("--size is like 1180x760, --scale like 1.5".to_string());
            };
            let home = home.ok_or("neither KIT_HOME nor LOCALAPPDATA is set")?;
            let page = text("--page").unwrap_or_default();
            win::shot(home, file.as_ref(), &page, size, scale).map_err(|e| e.to_string())
        })();
        // No message box here: whoever takes pictures has nobody to click it away.
        if let Err(e) = done {
            eprintln!("studio kit: {e}");
            std::process::exit(1);
        }
        return;
    }

    std::panic::set_hook(Box::new(|e| win::tell(&format!("studio kit has to close.\n\n{e}"))));
    let count = std::env::args_os().any(|a| a == OsString::from("--count"));
    let done = match home {
        Some(home) => win::run(home, count).map_err(|e| e.to_string()),
        None => Err("Neither KIT_HOME nor LOCALAPPDATA is set.".into()),
    };
    if let Err(e) = done {
        win::tell(&format!("studio kit could not open its window.\n\n{e}"));
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("The window is Windows only. Here: cargo test.");
}
