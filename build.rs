//! The name and the icon that Windows shows for kit.exe. After a change: `python draw.py` and `rc /fo kit.res kit.rc` in icon/.
fn main() {
    println!("cargo:rerun-if-changed=icon/kit.res");
    println!("cargo:rustc-link-arg-bins={}/icon/kit.res", env!("CARGO_MANIFEST_DIR"));
}
