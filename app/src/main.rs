#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]
#[allow(dead_code)] // until every part uses it
mod data;
#[allow(dead_code)] // until every part uses it
mod op;
#[allow(dead_code)] // until the window has its switch
mod phone;
#[allow(dead_code)] // until the window shows it
mod town;
mod view;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    let flag = |name: &str| std::env::args().skip_while(|a| a != name).nth(1);
    let home =
        flag("--home").or_else(|| std::env::var("KIT_HOME").ok()).unwrap_or_else(|| ".".into());
    let done = match flag("--shot") {
        Some(file) => win::shot(
            home.into(),
            &file,
            &flag("--page").unwrap_or_default(),
            flag("--scale").and_then(|s| s.parse().ok()).unwrap_or(1.5),
        ),
        None => win::run(home.into(), std::env::args().any(|a| a == "--count")),
    };
    if let Err(e) = done {
        eprintln!("studio kit: {e}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("The window is Windows only. Here: cargo test.");
}
