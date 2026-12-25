//! Puts the page into one file and gives the program its name and icon. After a change of those: `rc /fo app.res app.rc`.
use std::process::Command;

fn main() {
    let (dir, out) = (env!("CARGO_MANIFEST_DIR"), std::env::var("OUT_DIR").unwrap());
    for file in [
        "app.res",
        "build.mjs",
        "page.html",
        "page.js",
        "town.js",
        "host.js",
        "fox.png",
        "../board/core.ts",
    ] {
        println!("cargo:rerun-if-changed={file}");
    }
    let made = Command::new("node")
        .args([format!("{dir}/build.mjs"), format!("{out}/page.html")])
        .status();
    assert!(made.is_ok_and(|s| s.success()), "node could not make the page");
    // `cargo test` elsewhere has no use for it, and its linker does not know the format.
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        println!("cargo:rustc-link-arg-bins={dir}/app.res");
    }
}
