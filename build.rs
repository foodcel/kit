//! The name, the icon and the word about black boxes that Windows reads in kit.exe. After a change: `python draw.py` and `rc /fo kit.res kit.rc` in icon/.

/// Loaded when somebody first asks for them, and not at each of the thousands of short starts a day: 4 ms instead of 9 (F384).
const LATE: &str = "advapi32 bcrypt combase d2d1 d3d11 dwmapi dwrite gdi32 gdiplus iphlpapi ktmw32 mfplat mfreadwrite ole32 oleaut32 shell32 uiautomationcore user32 userenv ws2_32";

fn main() {
    println!("cargo:rerun-if-changed=icon/kit.res");
    let link = |what: &str| println!("cargo:rustc-link-arg-bins={what}");
    link(&format!("{}/icon/kit.res", env!("CARGO_MANIFEST_DIR")));
    LATE.split(' ').for_each(|dll| link(&format!("/DELAYLOAD:{dll}.dll")));
    link("delayimp.lib");
}
