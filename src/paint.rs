//! A canvas out of GDI+, which every Windows has: read a picture, draw a piece of one onto another, write words, save. `picture.rs` uses it, nobody else.
//! The second file that calls Windows (`win.rs` is the first). Elsewhere every call is an error, so that the rest builds there.

#[cfg(windows)]
pub use gdi::Canvas;
#[cfg(windows)]
mod gdi {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::{null, null_mut};
    use std::result::Result::Ok; // GDI+ has an `Ok` of its own
    use std::sync::Once;
    use windows_sys::Win32::Graphics::GdiPlus::*;
    use windows_sys::core::GUID;

    const RGB24: i32 = 0x21808;
    const JPEG: GUID = GUID::from_u128(0x557cf401_1a04_11d3_9a73_0000f81ef32e);
    const PNG: GUID = GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);

    pub struct Canvas {
        bitmap: *mut GpBitmap,
        pub wide: i32,
        pub high: i32,
    }

    fn ok(status: Status, what: &str) -> Result<(), String> {
        match status {
            0 => Ok(()),
            n => Err(format!("Windows could not {what} (GDI+ status {n})")),
        }
    }

    fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
        text.as_ref().encode_wide().chain([0]).collect()
    }

    impl Canvas {
        /// A black one.
        pub fn new(wide: i32, high: i32) -> Result<Canvas, String> {
            static START: Once = Once::new();
            START.call_once(|| {
                let how = GdiplusStartupInput {
                    GdiplusVersion: 1,
                    ..Default::default()
                };
                // No error here: without it the next call says 18, "not started".
                unsafe { GdiplusStartup(&mut 0, &how, null_mut()) };
            });
            let mut bitmap = null_mut();
            let status =
                unsafe { GdipCreateBitmapFromScan0(wide, high, 0, RGB24, null(), &mut bitmap) };
            ok(status, &format!("make a picture of {wide} x {high}"))?;
            Ok(Canvas { bitmap, wide, high })
        }

        /// JPEG or PNG. The file stays open as long as the canvas lives.
        pub fn open(path: &Path) -> Result<Canvas, String> {
            let mut it = Canvas::new(1, 1)?;
            unsafe {
                GdipDisposeImage(it.bitmap.cast());
                it.bitmap = null_mut();
                let status = GdipCreateBitmapFromFile(wide(path).as_ptr(), &mut it.bitmap);
                ok(status, &format!("read the picture {}", path.display()))?;
                let (mut w, mut h) = (0, 0);
                GdipGetImageWidth(it.bitmap.cast(), &mut w);
                GdipGetImageHeight(it.bitmap.cast(), &mut h);
                (it.wide, it.high) = (w as i32, h as i32);
            }
            Ok(it)
        }

        fn with(&mut self, draw: impl FnOnce(*mut GpGraphics) -> Status) -> Result<(), String> {
            let mut on = null_mut();
            unsafe {
                ok(
                    GdipGetImageGraphicsContext(self.bitmap.cast(), &mut on),
                    "draw",
                )?;
                let status = draw(on);
                GdipDeleteGraphics(on);
                ok(status, "draw")
            }
        }

        /// The piece `[x, y, wide, high]` of another picture onto the place `to` of this one, shrunk smoothly when `to` is smaller.
        pub fn draw(&mut self, from: &Canvas, piece: [i32; 4], to: [i32; 4]) -> Result<(), String> {
            let ([x, y, w, h], [tx, ty, tw, th]) = (piece, to);
            self.with(|on| unsafe {
                GdipSetInterpolationMode(on, InterpolationModeHighQualityBicubic);
                GdipSetPixelOffsetMode(on, PixelOffsetModeHalf);
                let image = from.bitmap.cast();
                GdipDrawImageRectRectI(
                    on,
                    image,
                    tx,
                    ty,
                    tw,
                    th,
                    x,
                    y,
                    w,
                    h,
                    UnitPixel,
                    null(),
                    0,
                    null_mut(),
                )
            })
        }

        /// One white line of 15 pixels, cut with dots where it does not fit.
        pub fn write(
            &mut self,
            words: &str,
            x: i32,
            y: i32,
            wide_at_most: i32,
        ) -> Result<(), String> {
            let place = RectF {
                X: x as f32,
                Y: y as f32,
                Width: wide_at_most as f32,
                Height: 22.0,
            };
            let (mut family, mut font, mut brush, mut format) =
                (null_mut(), null_mut(), null_mut(), null_mut());
            self.with(|on| unsafe {
                GdipCreateFontFamilyFromName(wide("Segoe UI").as_ptr(), null_mut(), &mut family);
                GdipCreateFont(family, 15.0, 0, UnitPixel, &mut font);
                GdipCreateSolidFill(0xFFFF_FFFF, &mut brush);
                GdipCreateStringFormat(StringFormatFlagsNoWrap, 0, &mut format);
                GdipSetStringFormatTrimming(format, StringTrimmingEllipsisCharacter);
                GdipSetTextRenderingHint(on, TextRenderingHintAntiAliasGridFit);
                let status = GdipDrawString(
                    on,
                    wide(words).as_ptr(),
                    -1,
                    font,
                    &place,
                    format,
                    brush.cast(),
                );
                GdipDeleteStringFormat(format);
                GdipDeleteBrush(brush.cast());
                GdipDeleteFont(font);
                GdipDeleteFontFamily(family);
                status
            })
        }

        /// Every pixel's three colours, row by row.
        pub fn pixels(&self) -> Result<Vec<u8>, String> {
            let (all, mut held) = (
                Rect {
                    X: 0,
                    Y: 0,
                    Width: self.wide,
                    Height: self.high,
                },
                BitmapData::default(),
            );
            unsafe {
                let status = GdipBitmapLockBits(
                    self.bitmap,
                    &all,
                    ImageLockModeRead as u32,
                    RGB24,
                    &mut held,
                );
                ok(status, "look at the picture")?;
                let mut out = Vec::with_capacity((self.wide * self.high * 3) as usize);
                for y in 0..self.high as isize {
                    let row = held.Scan0.cast::<u8>().offset(y * held.Stride as isize);
                    out.extend_from_slice(std::slice::from_raw_parts(row, self.wide as usize * 3));
                }
                GdipBitmapUnlockBits(self.bitmap, &mut held);
                Ok(out)
            }
        }

        /// PNG when the name ends so, else JPEG: at quality 88 text of 12 pixels stays clean, at the 75 of GDI+ it gets a halo.
        pub fn save(&self, to: &Path) -> Result<(), String> {
            let png = to
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("png"));
            let mut quality = 88u32;
            let one = EncoderParameter {
                Guid: EncoderQuality,
                NumberOfValues: 1,
                Type: 4,
                Value: (&raw mut quality).cast(),
            };
            let how = EncoderParameters {
                Count: 1,
                Parameter: [one],
            };
            let (kind, how) = if png {
                (PNG, null())
            } else {
                (JPEG, &raw const how)
            };
            let status =
                unsafe { GdipSaveImageToFile(self.bitmap.cast(), wide(to).as_ptr(), &kind, how) };
            ok(status, &format!("write the picture {}", to.display()))
        }
    }

    impl Drop for Canvas {
        fn drop(&mut self) {
            unsafe { GdipDisposeImage(self.bitmap.cast()) };
        }
    }
}

#[cfg(not(windows))]
pub struct Canvas {
    pub wide: i32,
    pub high: i32,
}
#[cfg(not(windows))]
#[rustfmt::skip]
mod elsewhere {
    use super::Canvas;
    use std::path::Path;
    type No<T> = Result<T, String>;
    const NO: &str = "pictures need Windows";
    impl Canvas {
        pub fn new(_: i32, _: i32) -> No<Canvas> { Err(NO.into()) }
        pub fn open(_: &Path) -> No<Canvas> { Err(NO.into()) }
        pub fn draw(&mut self, _: &Canvas, _: [i32; 4], _: [i32; 4]) -> No<()> { Err(NO.into()) }
        pub fn write(&mut self, _: &str, _: i32, _: i32, _: i32) -> No<()> { Err(NO.into()) }
        pub fn pixels(&self) -> No<Vec<u8>> { Err(NO.into()) }
        pub fn save(&self, _: &Path) -> No<()> { Err(NO.into()) }
    }
}
