//! studio kit: one window on kit's folder. The page inside (page.js) draws; host.rs answers what it asks. Closed, nothing of it runs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod host;

use std::cell::RefCell;
use std::fmt::Debug;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::{Mutex, OnceLock};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::Win32::Foundation::{COLORREF, E_POINTER, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::CreateSolidBrush;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetDpiForWindow,
    SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, w};

type Res<T> = Result<T, String>;
fn say(e: impl Debug) -> String {
    format!("{e:?}")
}

const NAME: PCWSTR = w!("studio kit");
const PAGE: &str = "https://studio-kit.example/"; // answered from our own folder, never from the net
/// Answers on their way from a worker to the page: only the window's own thread may talk to it.
static SAID: Mutex<Vec<HSTRING>> = Mutex::new(vec![]);
/// The app's own folder: the page, the web view's files, and where the window was.
static OWN: OnceLock<PathBuf> = OnceLock::new();
thread_local! { static VIEW: RefCell<Option<(ICoreWebView2Controller, ICoreWebView2)>> = const { RefCell::new(None) }; }

fn main() {
    if let Err(e) = start() {
        tell(&format!("studio kit could not open its window.\n\n{e}"));
    }
}

fn tell(text: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(text), NAME, MB_ICONERROR) };
}

fn start() -> Res<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // Open already: that window comes to the front.
        if let Ok(window) =
            FindWindowW(NAME, None).and_then(|w| IsWindowVisible(w).ok().map(|()| w))
        {
            if IsIconic(window).as_bool() {
                let _ = ShowWindow(window, SW_RESTORE);
            }
            let _ = SetForegroundWindow(window);
            return Ok(());
        }
        let home = host::home()?;
        let local = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set")?;
        let own = OWN.get_or_init(|| PathBuf::from(local).join("studio-kit"));
        std::fs::create_dir_all(own.join("page")).map_err(say)?;
        std::fs::write(
            own.join("page/index.html"),
            include_str!(concat!(env!("OUT_DIR"), "/page.html")),
        )
        .map_err(say)?;
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().map_err(say)?;
        let window = open(own)?;
        show(window, own, home)?;
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Ok(())
    }
}

/// The window itself: Windows' own frame in the page's dark, where he left it.
unsafe fn open(own: &PathBuf) -> Res<HWND> {
    unsafe {
        let module = GetModuleHandleW(None).map_err(say)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(on),
            hInstance: module.into(),
            lpszClassName: NAME,
            hIcon: LoadIconW(Some(module.into()), PCWSTR(1 as _)).map_err(say)?,
            hCursor: LoadCursorW(None, IDC_ARROW).map_err(say)?,
            hbrBackground: CreateSolidBrush(COLORREF(0x001b_1a1a)),
            ..Default::default()
        };
        RegisterClassW(&class);
        let size = |px: i32, most| (px * GetDpiForSystem() as i32 / 96).min(GetSystemMetrics(most));
        let window = CreateWindowExW(
            Default::default(),
            NAME,
            NAME,
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            size(1356, SM_CXFULLSCREEN),
            size(919, SM_CYFULLSCREEN),
            None,
            None,
            Some(module.into()),
            None,
        )
        .map_err(say)?;
        for (what, value) in
            [(DWMWA_USE_IMMERSIVE_DARK_MODE, 1u32), (DWMWA_CAPTION_COLOR, 0x0016_1515)]
        {
            let _ = DwmSetWindowAttribute(window, what, &value as *const u32 as _, 4); // Windows 10 knows only the first
        }
        match std::fs::read(own.join("window")) {
            Ok(b) if b.len() == size_of::<WINDOWPLACEMENT>() => {
                let mut place = std::ptr::read_unaligned(b.as_ptr().cast::<WINDOWPLACEMENT>());
                if place.showCmd != SW_SHOWMAXIMIZED.0 as u32 {
                    place.showCmd = SW_SHOWNORMAL.0 as u32;
                }
                let _ = SetWindowPlacement(window, &place); // brings it back onto a screen that is there
            }
            _ => drop(ShowWindow(window, SW_SHOWNORMAL)),
        }
        Ok(window)
    }
}

/// The page in the window, and the way for its questions.
unsafe fn show(window: HWND, own: &PathBuf, home: PathBuf) -> Res<()> {
    unsafe {
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", own.join("web"));
        std::env::set_var("WEBVIEW2_DEFAULT_BACKGROUND_COLOR", "0xFF1A1A1B"); // no white flash
        let (tx, rx) = channel();
        CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
            Box::new(|done| CreateCoreWebView2Environment(&done).map_err(Error::WindowsError)),
            Box::new(move |code, made| code.map(|()| drop(tx.send(made)))),
        )
        .map_err(say)?;
        let web = rx.recv().ok().flatten().ok_or("Windows' web view does not start")?;
        let (tx, rx) = channel();
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |done| {
                web.CreateCoreWebView2Controller(window, &done).map_err(Error::WindowsError)
            }),
            Box::new(move |code, made| code.map(|()| drop(tx.send(made)))),
        )
        .map_err(say)?;
        let control = rx.recv().ok().flatten().ok_or("Windows' web view does not open")?;
        page(window, own, home, &control).map_err(say)?;
        fit(window, &control);
        let core = control.CoreWebView2().map_err(say)?;
        VIEW.set(Some((control, core)));
        Ok(())
    }
}

unsafe fn page(
    window: HWND,
    own: &PathBuf,
    home: PathBuf,
    control: &ICoreWebView2Controller,
) -> windows::core::Result<()> {
    unsafe {
        let core = control.CoreWebView2()?;
        let set = core.Settings()?;
        set.SetAreDefaultContextMenusEnabled(false)?;
        set.SetAreDevToolsEnabled(cfg!(debug_assertions))?;
        set.SetIsStatusBarEnabled(false)?;
        set.cast::<ICoreWebView2Settings3>()?.SetAreBrowserAcceleratorKeysEnabled(false)?;

        let (mut token, to) = (0, window.0 as isize);
        core.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                let mut text = PWSTR::null();
                args.ok_or(E_POINTER)?.WebMessageAsJson(&mut text)?;
                let (text, home) = (CoTaskMemPWSTR::from(text).to_string(), home.clone());
                // Each question on a thread of its own: a slow one (a chat's name takes a second) holds up nobody.
                std::thread::spawn(move || {
                    let q: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
                    let said = match host::answer(&home, &q) {
                        Ok(ok) => serde_json::json!({ "id": q["id"], "ok": ok }),
                        Err(e) => serde_json::json!({ "id": q["id"], "error": e }),
                    };
                    SAID.lock().unwrap().push(said.to_string().into());
                    let _ = PostMessageW(Some(HWND(to as _)), WM_APP, WPARAM(0), LPARAM(0));
                });
                Ok(())
            })),
            &mut token,
        )?;
        // Nothing but our own page, also when a file is dropped on it: whatever is shown here may ask.
        core.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(|_, args| {
                let (args, mut uri) = (args.ok_or(E_POINTER)?, PWSTR::null());
                args.Uri(&mut uri)?;
                args.SetCancel(!CoTaskMemPWSTR::from(uri).to_string().starts_with(PAGE))
            })),
            &mut token,
        )?;
        core.add_ProcessFailed(&ProcessFailedEventHandler::create(Box::new(move |core, args| {
            let mut kind = Default::default();
            args.ok_or(E_POINTER)?.ProcessFailedKind(&mut kind)?;
            match kind {
                COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => {
                    VIEW.set(None);
                    tell("Windows ended the web view, maybe for want of memory. Please open studio kit again.");
                    DestroyWindow(HWND(to as _))
                }
                COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => core.ok_or(E_POINTER)?.Reload(),
                _ => Ok(()), // Windows mends the others itself
            }
        })), &mut token)?;

        let folder = HSTRING::from(own.join("page").as_path());
        core.cast::<ICoreWebView2_3>()?.SetVirtualHostNameToFolderMapping(
            w!("studio-kit.example"),
            &folder,
            COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY,
        )?;
        core.Navigate(&HSTRING::from(format!("{PAGE}index.html")))
    }
}

fn fit(window: HWND, control: &ICoreWebView2Controller) {
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(window, &mut r);
        let _ = control.SetBounds(r);
    }
}

/// What Windows tells the window.
extern "system" fn on(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let view = VIEW.with_borrow(Clone::clone);
    unsafe {
        match (msg, view) {
            (WM_APP, Some((_, core))) => {
                let said = std::mem::take(&mut *SAID.lock().unwrap()); // the lock goes before the page hears of it
                for text in said {
                    let _ = core.PostWebMessageAsJson(&text);
                }
            }
            (WM_SIZE, Some((control, core))) => {
                // Minimised it rests: the page stops asking, and Windows may take its memory back.
                let rests = w.0 as u32 == SIZE_MINIMIZED;
                let _ = control.SetIsVisible(!rests);
                if let Ok(core) = core.cast::<ICoreWebView2_19>() {
                    let _ = core.SetMemoryUsageTargetLevel(if rests {
                        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                    } else {
                        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                    });
                }
                if !rests {
                    fit(window, &control);
                }
            }
            (WM_MOVE, Some((control, _))) => drop(control.NotifyParentWindowPositionChanged()),
            (WM_SETFOCUS, Some((control, _))) => {
                drop(control.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC))
            }
            (WM_DPICHANGED, _) => {
                let r = *(l.0 as *const RECT);
                let _ = SetWindowPos(
                    window,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            (WM_GETMINMAXINFO, _) => {
                let px = |n: i32| n * GetDpiForWindow(window) as i32 / 96;
                (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize =
                    windows::Win32::Foundation::POINT { x: px(380), y: px(320) };
            }
            // Out of sight at once, but a click of just before (a yes) still gets its second to be written.
            (WM_CLOSE, _) => {
                let _ = ShowWindow(window, SW_HIDE);
                SetTimer(Some(window), 1, 1000, None);
            }
            (WM_TIMER, _) => drop(DestroyWindow(window)),
            (WM_DESTROY, view) => {
                let mut place = WINDOWPLACEMENT {
                    length: size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                if let (Some(own), Ok(())) = (OWN.get(), GetWindowPlacement(window, &mut place)) {
                    let bytes = std::slice::from_raw_parts(
                        (&raw const place).cast::<u8>(),
                        size_of::<WINDOWPLACEMENT>(),
                    );
                    let _ = std::fs::write(own.join("window"), bytes);
                }
                if let Some((control, _)) = view {
                    VIEW.set(None);
                    let _ = control.Close();
                }
                PostQuitMessage(0);
            }
            _ => return DefWindowProcW(window, msg, w, l),
        }
    }
    LRESULT(0)
}
