//! The window, and how it is drawn: Direct2D draws, DirectWrite sets the text, WIC reads and writes the pictures.
use crate::data::{Data, Reader};
use crate::view::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Time::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;
use windows_numerics::{Matrix3x2, Vector2};

const NEW_DATA: u32 = WM_APP;
const NEW_PICTURE: u32 = WM_APP + 1;
const LEAST: (i32, i32) = (860, 480);

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
/// Local time minus world time in ms, as of now: a clock change moves the hours of the whole graph.
fn zone() -> i64 {
    let mut z = TIME_ZONE_INFORMATION::default();
    let summer = unsafe { GetTimeZoneInformation(&mut z) } == 2;
    -60_000 * (z.Bias + if summer { z.DaylightBias } else { z.StandardBias }) as i64
}

// ---- Text

struct Fonts {
    write: IDWriteFactory,
    /// One for each `Type`.
    formats: Vec<IDWriteTextFormat>,
}

impl Fonts {
    fn new() -> Result<Self> {
        unsafe {
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut all = None;
            write.GetSystemFontCollection(&mut all, false)?;
            let all = all.ok_or(E_FAIL)?;
            // Windows 11, Windows 10, and for Wine the open font of the same widths.
            let family = |first: &str| {
                let there = |name: &&str| {
                    let (mut i, mut yes) = (0, BOOL(0));
                    all.FindFamilyName(&HSTRING::from(*name), &mut i, &mut yes).is_ok()
                        && yes.as_bool()
                };
                HSTRING::from(
                    [first, "Segoe UI", "Selawik"].into_iter().find(there).unwrap_or("Segoe UI"),
                )
            };
            let (small, big) =
                (family("Segoe UI Variable Text"), family("Segoe UI Variable Display"));
            let mut formats = Vec::new();
            for (name, bold, size) in [
                (&small, false, 12.0),
                (&small, true, 12.0),
                (&small, false, 14.0),
                (&small, true, 14.0),
                (&big, true, 24.0),
            ] {
                let weight =
                    if bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
                let f = write.CreateTextFormat(
                    name,
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("en-us"),
                )?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                let dots = write.CreateEllipsisTrimmingSign(&f)?;
                f.SetTrimming(
                    &DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        ..Default::default()
                    },
                    &dots,
                )?;
                formats.push(f);
            }
            Ok(Fonts { write, formats })
        }
    }

    fn set(&self, text: &str, font: Type, w: f32, h: f32) -> Result<IDWriteTextLayout> {
        let units: Vec<u16> = text.encode_utf16().collect();
        unsafe { self.write.CreateTextLayout(&units, &self.formats[font as usize], w, h) }
    }

    fn wide(&self, text: &str, font: Type) -> f32 {
        let mut m = DWRITE_TEXT_METRICS::default();
        let _ = self.set(text, font, 9999.0, 100.0).and_then(|t| unsafe { t.GetMetrics(&mut m) });
        m.widthIncludingTrailingWhitespace
    }

    /// Where each letter begins: UTF-16 units and points from the left, and the end of the text.
    /// DirectWrite's own HitTest functions would also do right-to-left text, but they are empty in Wine, so nobody could try them there.
    fn edges(t: &IDWriteTextLayout) -> Vec<(usize, f32)> {
        let (mut n, mut all) = (0, vec![(0, 0.0)]);
        unsafe {
            // The first call only says how many there are.
            let _ = t.GetClusterMetrics(None, &mut n);
            let mut m = vec![DWRITE_CLUSTER_METRICS::default(); n as usize];
            if t.GetClusterMetrics(Some(&mut m), &mut n).is_ok() {
                for m in m {
                    let end = all[all.len() - 1];
                    all.push((end.0 + m.length as usize, end.1 + m.width));
                }
            }
        }
        all
    }

    /// The place in a text that is nearest to `x`; `inside`: the letter under it, for the double click.
    fn spot(&self, (r, text, font): (Rect, &str, Type), x: f32, inside: bool) -> usize {
        let Ok(t) = self.set(text, font, r.w, r.h) else { return 0 };
        let edges = Self::edges(&t);
        let past =
            |e: &&[(usize, f32)]| x - r.x >= if inside { e[1].1 } else { (e[0].1 + e[1].1) / 2.0 };
        edges[edges.windows(2).take_while(past).count()].0
    }
}

// ---- Pictures

struct Pixels {
    w: u32,
    h: u32,
    bgra: Vec<u8>,
}

/// A picture as small as it is shown, still covering `w` x `h`: the files are up to 4,000 pixels wide.
fn read_picture(path: &Path, w: u32, h: u32) -> Result<Pixels> {
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let file = wic.CreateDecoderFromFilename(
            &HSTRING::from(path),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )?;
        let frame = file.GetFrame(0)?;
        let (mut fw, mut fh) = (0, 0);
        frame.GetSize(&mut fw, &mut fh)?;
        let scale = (w as f64 / fw.max(1) as f64).max(h as f64 / fh.max(1) as f64);
        let (w, h) = (
            ((fw as f64 * scale).round() as u32).max(1),
            ((fh as f64 * scale).round() as u32).max(1),
        );
        // First the format, then the size: a scaled picture with a palette would be wrong.
        let plain = wic.CreateFormatConverter()?;
        plain.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let small = wic.CreateBitmapScaler()?;
        small.Initialize(&plain, w, h, WICBitmapInterpolationModeFant)?;
        let mut bgra = vec![0; w as usize * h as usize * 4];
        small.CopyPixels(std::ptr::null(), w * 4, &mut bgra)?;
        Ok(Pixels { w, h, bgra })
    }
}

/// File, when it was made, width and height on the screen.
type Key = (PathBuf, Option<i64>, u32, u32);

// ---- Drawing

fn frect(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h }
}
fn color(c: u32) -> D2D1_COLOR_F {
    let part = |shift: u32| (c >> shift & 255) as f32 / 255.0;
    D2D1_COLOR_F { r: part(16), g: part(8), b: part(0), a: part(24) }
}
const FORMAT: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT {
    format: DXGI_FORMAT_B8G8R8A8_UNORM,
    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
};

/// What belongs to one graphics device: made again when the device is lost.
struct Canvas {
    on: ID2D1RenderTarget,
    brush: ID2D1SolidColorBrush,
    pictures: HashMap<Key, ID2D1Bitmap>,
    scale: f32,
}

impl Canvas {
    fn new(on: ID2D1RenderTarget, scale: f32) -> Result<Self> {
        unsafe {
            let brush = on.CreateSolidColorBrush(&color(!0), None)?;
            Ok(Canvas { on, brush, pictures: HashMap::new(), scale })
        }
    }

    fn key(&self, r: Rect, path: &Path, at: Option<i64>) -> Key {
        (path.into(), at, (r.w * self.scale).round() as u32, (r.h * self.scale).round() as u32)
    }

    fn keep(&mut self, key: Key, p: &Pixels) -> Result<()> {
        if self.pictures.len() >= 8 {
            self.pictures.clear();
        }
        let how = D2D1_BITMAP_PROPERTIES {
            pixelFormat: FORMAT,
            dpiX: 96.0 * self.scale,
            dpiY: 96.0 * self.scale,
        };
        let map = unsafe {
            self.on.CreateBitmap(
                D2D_SIZE_U { width: p.w, height: p.h },
                Some(p.bgra.as_ptr().cast()),
                p.w * 4,
                &how,
            )?
        };
        self.pictures.insert(key, map);
        Ok(())
    }

    /// Draws all of it. Gives back the pictures that are not here yet.
    fn draw(&self, s: &Scene, fonts: &Fonts, marked: Option<(Spot, Spot)>) -> Result<Vec<Key>> {
        let (on, brush) = (&self.on, &self.brush);
        let (mut missing, mut piece) = (Vec::new(), 0);
        unsafe {
            on.BeginDraw();
            on.Clear(Some(&color(BG)));
            for op in &s.ops {
                match op {
                    Op::Fill { r, round, color: c } => {
                        brush.SetColor(&color(*c));
                        if *round > 0.0 {
                            on.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: frect(*r),
                                    radiusX: *round,
                                    radiusY: *round,
                                },
                                brush,
                            );
                        } else {
                            // On whole pixels, so that neighbours neither blend nor leave a gap.
                            let snap = |v: f32| (v * self.scale).round() / self.scale;
                            let f = frect(*r);
                            let mut f = D2D_RECT_F {
                                left: snap(f.left),
                                top: snap(f.top),
                                right: snap(f.right),
                                bottom: snap(f.bottom),
                            };
                            if r.h > 0.0 {
                                f.bottom = f.bottom.max(f.top + 1.0 / self.scale);
                            }
                            on.FillRectangle(&f, brush);
                        }
                    }
                    Op::Ring { r, round, color: c } => {
                        brush.SetColor(&color(*c));
                        on.DrawRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: frect(*r),
                                radiusX: *round,
                                radiusY: *round,
                            },
                            brush,
                            2.0,
                            None,
                        );
                    }
                    Op::Path { points, color: c } => {
                        brush.SetColor(&color(*c));
                        for p in points.windows(2) {
                            on.DrawLine(
                                Vector2 { x: p[0].0, y: p[0].1 },
                                Vector2 { x: p[1].0, y: p[1].1 },
                                brush,
                                1.4,
                                None,
                            );
                        }
                    }
                    Op::Text { r, text, font, right, color: c, copy } => {
                        let t = fonts.set(text, *font, r.w, r.h)?;
                        if *right {
                            t.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)?;
                        }
                        if *copy {
                            if let Some((a, b)) =
                                marked.filter(|(a, b)| a.0 <= piece && piece <= b.0)
                            {
                                let from = if a.0 == piece { a.1 } else { 0 };
                                let to =
                                    if b.0 == piece { b.1 } else { text.encode_utf16().count() };
                                let edges = Fonts::edges(&t);
                                let x = |unit| {
                                    edges.iter().find(|e| e.0 >= unit).map_or(r.w, |e| e.1.min(r.w))
                                };
                                if to > from {
                                    brush.SetColor(&color(0xff2f5d73));
                                    on.FillRectangle(
                                        &frect(rect(r.x + x(from), r.y, x(to) - x(from), r.h)),
                                        brush,
                                    );
                                }
                            }
                            piece += 1;
                        }
                        brush.SetColor(&color(*c));
                        on.DrawTextLayout(
                            Vector2 { x: r.x, y: r.y },
                            &t,
                            brush,
                            D2D1_DRAW_TEXT_OPTIONS_CLIP,
                        );
                    }
                    Op::Picture { r, path, at } => {
                        let round =
                            D2D1_ROUNDED_RECT { rect: frect(*r), radiusX: 6.0, radiusY: 6.0 };
                        let key = self.key(*r, path, *at);
                        if let Some(map) = self.pictures.get(&key) {
                            // What sticks out over the place is cut on both sides alike.
                            let size = map.GetSize();
                            let to = Matrix3x2::translation(
                                r.x + (r.w - size.width) / 2.0,
                                r.y + (r.h - size.height) / 2.0,
                            );
                            let paint = on.CreateBitmapBrush(
                                map,
                                None,
                                Some(&D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: to }),
                            )?;
                            on.FillRoundedRectangle(&round, &paint);
                        } else {
                            brush.SetColor(&color(0xff1e1e20));
                            on.FillRoundedRectangle(&round, brush);
                            missing.push(key);
                        }
                    }
                    Op::Clip(r) => on.PushAxisAlignedClip(&frect(*r), D2D1_ANTIALIAS_MODE_ALIASED),
                    Op::Unclip => on.PopAxisAlignedClip(),
                }
            }
            on.EndDraw(None, None)?;
        }
        Ok(missing)
    }
}

// ---- The window

struct App {
    hwnd: HWND,
    ui: Ui,
    d2d: ID2D1Factory,
    fonts: Fonts,
    canvas: Option<(ID2D1HwndRenderTarget, Canvas)>,
    /// What is on the screen, or will be with the next WM_PAINT.
    scene: Scene,
    /// Where the selection began and where it is now.
    marked: Option<(Spot, Spot)>,
    marking: bool,
    asked: Vec<Key>,
    drawn: u64,
    count: bool,
}

impl App {
    fn scale(&self) -> f32 {
        unsafe { GetDpiForWindow(self.hwnd) as f32 / 96.0 }
    }
    fn pixels(&self) -> D2D_SIZE_U {
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(self.hwnd, &mut r) };
        D2D_SIZE_U { width: r.right.max(1) as u32, height: r.bottom.max(1) as u32 }
    }
    fn selection(&self) -> Option<(Spot, Spot)> {
        self.marked.map(|(a, b)| (a.min(b), a.max(b))).filter(|(a, b)| a != b)
    }
    fn again(&self) {
        let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
    }

    /// Lays the window out and asks for a drawing only when it is not what is there already.
    fn refresh(&mut self) {
        let (now, px, scale) = (now(), self.pixels(), self.scale());
        let moves = self.ui.moves(now);
        let scene =
            self.ui.scene((px.width as f32 / scale, px.height as f32 / scale), now, &|t, f| {
                self.fonts.wide(t, f)
            });
        if scene.pieces().count() != self.scene.pieces().count() {
            (self.marked, self.marking) = (None, false);
        }
        if moves || scene != self.scene {
            self.scene = scene;
            self.again();
        }
    }

    fn paint(&mut self) {
        let mut ps = PAINTSTRUCT::default();
        unsafe { BeginPaint(self.hwnd, &mut ps) };
        // The size may have changed without a message that got through.
        self.refresh();
        let done = self.draw();
        let _ = unsafe { EndPaint(self.hwnd, &ps) };
        match done {
            Ok(()) => {
                self.drawn += 1;
                // EndDraw waited for the display, so this goes on at its pace.
                if self.ui.moves(now()) {
                    self.again();
                }
            }
            Err(e) => {
                let had = self.canvas.take().is_some();
                self.asked.clear();
                // A lost device is made again at once; anything else, or a second failure, with the next change.
                if had && e.code() == D2DERR_RECREATE_TARGET {
                    self.again();
                }
            }
        }
    }

    fn draw(&mut self) -> Result<()> {
        let (size, scale) = (self.pixels(), self.scale());
        if self.canvas.as_ref().is_none_or(|c| c.1.scale != scale) {
            unsafe {
                let how = D2D1_RENDER_TARGET_PROPERTIES {
                    dpiX: 96.0 * scale,
                    dpiY: 96.0 * scale,
                    ..Default::default()
                };
                let on = self.d2d.CreateHwndRenderTarget(
                    &how,
                    &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                        hwnd: self.hwnd,
                        pixelSize: size,
                        ..Default::default()
                    },
                )?;
                // The smoothing the owner has set for this display.
                if let Ok(p) = self.fonts.write.CreateMonitorRenderingParams(MonitorFromWindow(
                    self.hwnd,
                    MONITOR_DEFAULTTONEAREST,
                )) {
                    on.SetTextRenderingParams(&p);
                }
                self.canvas = Some((on.clone(), Canvas::new(on.cast()?, scale)?));
            }
        }
        let marked = self.selection();
        let (on, canvas) = self.canvas.as_ref().unwrap();
        unsafe {
            let was = on.GetPixelSize();
            if (was.width, was.height) != (size.width, size.height) {
                on.Resize(&size)?;
            }
        }
        for key in canvas.draw(&self.scene, &self.fonts, marked)? {
            self.ask(key);
        }
        Ok(())
    }

    /// Reads a picture on a thread of its own: a big one takes a tenth of a second.
    fn ask(&mut self, key: Key) {
        if self.asked.contains(&key) {
            return;
        }
        self.asked.push(key.clone());
        let hwnd = self.hwnd.0 as isize;
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let got = read_picture(&key.0, key.2, key.3).ok();
            post(hwnd, NEW_PICTURE, (key, got));
        });
    }

    fn spot(&self, at: (f32, f32), inside: bool) -> Option<Spot> {
        let i = self.scene.nearest(at)?;
        Some((i, self.fonts.spot(self.scene.pieces().nth(i)?, at.0, inside)))
    }
    fn on_text(&self, at: (f32, f32)) -> bool {
        self.scene.hit(at).is_none() && self.scene.pieces().any(|p| p.0.has(at))
    }

    fn press(&mut self, at: (f32, f32), twice: bool) {
        self.ui.keys = false;
        self.marked = None;
        match self.scene.hit(at) {
            Some(Hit::Tab(page)) => self.ui.page = page,
            Some(Hit::Job(id)) => self.ui.open(Some(id), now()),
            Some(Hit::Close) => self.ui.open(None, now()),
            None if self.scene.pieces().next().is_some_and(|p| at.0 >= p.0.x - 20.0) => {
                if twice {
                    let word = self
                        .spot(at, true)
                        .and_then(|s| Some((s.0, word_at(self.scene.pieces().nth(s.0)?.1, s.1))));
                    self.marked = word.map(|(i, (a, b))| ((i, a), (i, b)));
                } else {
                    self.marked = self.spot(at, false).map(|s| (s, s));
                    self.marking = self.marked.is_some();
                    unsafe { SetCapture(self.hwnd) };
                }
            }
            None => {}
        }
        self.again();
    }

    fn key(&mut self, key: VIRTUAL_KEY) {
        let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        let high = self.scene.size.1;
        match key {
            VK_UP => self.ui.step(-1, high, now()),
            VK_DOWN => self.ui.step(1, high, now()),
            VK_HOME => self.ui.step(-9999, high, now()),
            VK_END => self.ui.step(9999, high, now()),
            VK_RETURN if self.ui.page == Page::Now => self.ui.open(self.ui.cursor, now()),
            VK_ESCAPE => self.ui.open(None, now()),
            VK_TAB if held(VK_CONTROL) => {
                self.ui.page = if self.ui.page == Page::Now { Page::Pc } else { Page::Now }
            }
            VK_A if held(VK_CONTROL) => {
                let last = self
                    .scene
                    .pieces()
                    .enumerate()
                    .last()
                    .map(|(i, p)| (i, p.1.encode_utf16().count()));
                self.marked = last.map(|l| ((0, 0), l));
                self.again();
            }
            VK_C if held(VK_CONTROL) => {
                if let Some((a, b)) = self.selection() {
                    let _ = copy(self.hwnd, &self.scene.copied(a, b));
                }
            }
            _ => {}
        }
    }
}

fn copy(hwnd: HWND, text: &str) -> Result<()> {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        OpenClipboard(Some(hwnd))?;
        let put = || {
            EmptyClipboard()?;
            let m = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2)?;
            let to = GlobalLock(m).cast::<u16>();
            if to.is_null() {
                return Err(Error::from_thread());
            }
            to.copy_from_nonoverlapping(units.as_ptr(), units.len());
            let _ = GlobalUnlock(m);
            // From here on the memory is the clipboard's. 13: UTF-16 text.
            SetClipboardData(13, Some(HANDLE(m.0))).map(|_| ())
        };
        let done = put();
        CloseClipboard()?;
        done
    }
}

/// Hands something to the window's thread. When the window is gone, it is dropped here.
fn post<T>(hwnd: isize, message: u32, what: T) {
    let p = Box::into_raw(Box::new(what));
    unsafe {
        if PostMessageW(Some(HWND(hwnd as *mut c_void)), message, WPARAM(0), LPARAM(p as isize))
            .is_err()
        {
            drop(Box::from_raw(p));
        }
    }
}

thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }

extern "system" fn window(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Windows calls this again from inside some of its own functions. Those calls find the app taken and get the default answer.
    let done = APP.with(|app| {
        app.try_borrow_mut().ok().and_then(|mut app| handle(app.as_mut()?, message, w, l))
    });
    match (done, message) {
        (Some(r), _) => LRESULT(r),
        (None, WM_ERASEBKGND) => LRESULT(1),
        (None, WM_DPICHANGED) => unsafe {
            // Outside of the app's borrow, because it sends messages of its own.
            let r = *(l.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            LRESULT(0)
        },
        (None, WM_GETMINMAXINFO) => unsafe {
            let info = &mut *(l.0 as *mut MINMAXINFO);
            let scale = GetDpiForWindow(hwnd) as i32;
            info.ptMinTrackSize = POINT { x: LEAST.0 * scale / 96, y: LEAST.1 * scale / 96 };
            LRESULT(0)
        },
        (None, WM_DESTROY) => unsafe {
            PostQuitMessage(0);
            LRESULT(0)
        },
        _ => unsafe { DefWindowProcW(hwnd, message, w, l) },
    }
}

/// `None`: Windows does the usual.
fn handle(app: &mut App, message: u32, w: WPARAM, l: LPARAM) -> Option<isize> {
    let scale = app.scale();
    let point = |l: LPARAM| ((l.0 as i16) as f32 / scale, ((l.0 >> 16) as i16) as f32 / scale);
    match message {
        WM_PAINT => {
            app.paint();
            return Some(0);
        }
        NEW_DATA => {
            let data = unsafe { Box::from_raw(l.0 as *mut Data) };
            app.ui.take(*data, now());
            // Pictures that could not be read, half written ones too, get another try.
            app.asked.clear();
            if app.count {
                eprintln!("{} drawings", app.drawn);
            }
        }
        NEW_PICTURE => {
            let (key, got) = *unsafe { Box::from_raw(l.0 as *mut (Key, Option<Pixels>)) };
            if let (Some(p), Some((_, canvas))) = (got, &mut app.canvas)
                && canvas.keep(key, &p).is_ok()
            {
                app.again();
            }
        }
        WM_MOUSEMOVE => {
            let at = point(l);
            if app.ui.mouse.is_none() {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: app.hwnd,
                    dwHoverTime: 0,
                };
                let _ = unsafe { TrackMouseEvent(&mut t) };
            }
            app.ui.mouse = Some(at);
            if app.marking
                && let (Some(to), Some(m)) = (app.spot(at, false), &mut app.marked)
                && m.1 != to
            {
                m.1 = to;
                app.again();
            }
        }
        WM_MOUSELEAVE => app.ui.mouse = None,
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => app.press(point(l), message == WM_LBUTTONDBLCLK),
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            if std::mem::take(&mut app.marking) && message == WM_LBUTTONUP {
                let _ = unsafe { ReleaseCapture() };
            }
        }
        WM_MOUSEWHEEL => {
            let mut lines = 3u32;
            let _ = unsafe {
                SystemParametersInfoW(
                    SPI_GETWHEELSCROLLLINES,
                    0,
                    Some((&raw mut lines).cast()),
                    Default::default(),
                )
            };
            // Three lines a notch are 100 points, as in a browser. "One page a notch" comes as the biggest number.
            let notch = if lines == u32::MAX {
                app.scene.size.1 - 200.0
            } else {
                lines as f32 * 100.0 / 3.0
            };
            let by = -((w.0 >> 16) as i16) as f32 / 120.0 * notch;
            if app.ui.page == Page::Now {
                app.ui.wheel(
                    by,
                    app.ui.mouse.unwrap_or_default(),
                    app.scene.size,
                    app.scene.reach,
                    now(),
                );
            }
        }
        WM_KEYDOWN => app.key(VIRTUAL_KEY(w.0 as u16)),
        WM_SETCURSOR if l.0 as u16 as u32 == HTCLIENT => {
            let text = app.marking || app.ui.mouse.is_some_and(|m| app.on_text(m));
            unsafe { SetCursor(LoadCursorW(None, if text { IDC_IBEAM } else { IDC_ARROW }).ok()) };
            return Some(1);
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
            app.ui.still = still();
            // Made again with the smoothing that is set now.
            app.canvas = None;
            app.again();
            return None;
        }
        _ => return None,
    }
    app.refresh();
    Some(0)
}

fn still() -> bool {
    let mut on = BOOL(1);
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut on).cast()),
            Default::default(),
        )
    };
    !on.as_bool()
}

pub fn run(home: PathBuf, count: bool) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let me = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(window),
            hInstance: me,
            lpszClassName: w!("studio-kit"),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(Error::from_thread());
        }
        let hwnd = CreateWindowExW(
            Default::default(),
            w!("studio-kit"),
            w!("studio kit"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            800,
            600,
            None,
            None,
            Some(me),
            None,
        )?;
        let dark = BOOL(1);
        let _ =
            DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), 4);

        // The scale is known only now that the window is on a display.
        let dpi = GetDpiForWindow(hwnd);
        let mut r = RECT {
            right: SIZE.0 as i32 * dpi as i32 / 96,
            bottom: SIZE.1 as i32 * dpi as i32 / 96,
            ..Default::default()
        };
        AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, false, Default::default(), dpi)?;
        let mut screen =
            MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let (mut w, mut h) = (r.right - r.left, r.bottom - r.top);
        let mut place = (0, 0);
        if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut screen).as_bool()
        {
            let s = screen.rcWork;
            (w, h) = (w.min(s.right - s.left), h.min(s.bottom - s.top));
            place = ((s.left + s.right - w) / 2, (s.top + s.bottom - h) / 2);
        }
        SetWindowPos(hwnd, None, place.0, place.1, w, h, SWP_NOZORDER | SWP_NOACTIVATE)?;

        // Filled before it shows: no empty window first.
        let mut reader = Reader::new(home);
        let mut ui = Ui::default();
        ui.still = still();
        ui.take(reader.read(now(), zone(), None), now());
        let app = App {
            hwnd,
            ui,
            d2d: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
            fonts: Fonts::new()?,
            canvas: None,
            scene: Scene::default(),
            marked: None,
            marking: false,
            asked: Vec::new(),
            drawn: 0,
            count,
        };
        APP.set(Some(app));
        let to = hwnd.0 as isize;
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_secs(1));
                post(to, NEW_DATA, reader.read(now(), zone(), None));
            }
        });
        let _ = ShowWindow(hwnd, SW_SHOWDEFAULT);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            DispatchMessageW(&m);
        }
        APP.set(None);
        Ok(())
    }
}

/// The same drawing into a picture file, with no window at all.
pub fn shot(home: PathBuf, file: &str, page: &str, scale: f32) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let (now, fonts) = (now(), Fonts::new()?);
        let mut ui = Ui::default();
        (ui.still, ui.page) = (true, if page == "pc" { Page::Pc } else { Page::Now });
        ui.take(Reader::new(home).read(now, zone(), None), now);
        if page == "job" {
            ui.open(
                Some(
                    ui.data
                        .running
                        .first()
                        .ok_or_else(|| Error::new(E_FAIL, "no job runs, so none can be opened"))?
                        .id,
                ),
                now,
            );
        }
        ui.moves(now);
        let scene = ui.scene(SIZE, now, &|t, f| fonts.wide(t, f));

        let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let (w, h) = ((SIZE.0 * scale).round() as u32, (SIZE.1 * scale).round() as u32);
        let map = wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
        let how = D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: FORMAT,
            dpiX: 96.0 * scale,
            dpiY: 96.0 * scale,
            ..Default::default()
        };
        let on = d2d.CreateWicBitmapRenderTarget(&map, &how)?;
        // Not the display's smoothing: colour fringes are wrong on any other screen, and the design's pictures have none.
        on.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let mut canvas = Canvas::new(on, scale)?;
        for key in canvas.draw(&scene, &fonts, None)? {
            match read_picture(&key.0, key.2, key.3) {
                Ok(p) => canvas.keep(key, &p)?,
                Err(e) => eprintln!("studio kit: {}: {e}", key.0.display()),
            }
        }
        canvas.draw(&scene, &fonts, None)?;

        let stream = wic.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(file), GENERIC_WRITE.0)?;
        let png = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        png.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        png.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or(E_FAIL)?;
        frame.Initialize(None)?;
        frame.SetSize(w, h)?;
        let mut format = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&mut format)?;
        frame.WriteSource(&map, std::ptr::null())?;
        frame.Commit()?;
        png.Commit()
    }
}
