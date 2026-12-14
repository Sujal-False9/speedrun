//! Shell icons as RGBA pixels. Replaces Electron's `app.getFileIcon(path, { size: 'normal' })`
//! (main.cjs:132, 211), which on Windows is the 32 px shell icon from `SHGetFileInfo`.

use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GdiFlush, HBITMAP, HDC, HGDIOBJ, SelectObject,
};
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW};
use windows::Win32::UI::WindowsAndMessaging::{DI_MASK, DI_NORMAL, DestroyIcon, DrawIconEx, HICON};
use windows::core::HSTRING;

use crate::com::ComGuard;

/// Icon edge in pixels: Electron's `size: 'normal'` (32 x 32).
pub const ICON_SIZE: u32 = 32;

/// Straight (not premultiplied) RGBA pixels, row-major, top row first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The shell's icon for a file, folder, `.exe` or `.lnk`, at 32 x 32.
///
/// Replaces `app.getFileIcon(path, { size: 'normal' })` (main.cjs:132, 211). Returns `None` when
/// the shell has no icon (Electron's `catch { icon = null }`). Initialises COM on the calling
/// thread as `SHGetFileInfo` requires.
pub fn file_icon(path: &str) -> Option<Icon> {
    let _com = ComGuard::new();
    let hicon = shell_hicon(path)?;
    let icon = hicon_to_rgba(hicon, ICON_SIZE as i32);
    // SAFETY: `hicon` came from SHGetFileInfoW with SHGFI_ICON, so we own it and free it once.
    let _ = unsafe { DestroyIcon(hicon) };
    icon
}

fn shell_hicon(path: &str) -> Option<HICON> {
    let wide = HSTRING::from(path);
    let mut info = SHFILEINFOW::default();
    // SAFETY: `wide` is NUL-terminated and `info` is a valid SHFILEINFOW of the size we pass.
    let ok = unsafe {
        SHGetFileInfoW(
            &wide,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if ok == 0 || info.hIcon.is_invalid() { None } else { Some(info.hIcon) }
}

/// A 32bpp top-down DIB section selected into a memory DC. Frees both on drop.
struct Canvas {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    len: usize,
}

impl Canvas {
    fn new(size: i32) -> Option<Self> {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: plain GDI object creation. Every object created here is released in Drop or on
        // the failure path right below.
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return None;
            }
            let mut bits = std::ptr::null_mut();
            let Ok(bmp) = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(dc);
                return None;
            };
            if bits.is_null() {
                let _ = DeleteObject(bmp.into());
                let _ = DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bmp.into());
            Some(Canvas { dc, bmp, old, bits: bits.cast(), len: (size * size * 4) as usize })
        }
    }

    fn fill(&mut self, byte: u8) {
        // SAFETY: `bits` points at `len` bytes owned by the DIB section for this Canvas's life.
        unsafe {
            let _ = GdiFlush();
            std::ptr::write_bytes(self.bits, byte, self.len);
        }
    }

    fn pixels(&self) -> Vec<u8> {
        // SAFETY: as in `fill`; GdiFlush makes pending GDI drawing visible in the bits first.
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts(self.bits, self.len).to_vec()
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: restores the DC's original bitmap, then frees the objects `new` created.
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Renders `hicon` at `size` and returns straight RGBA. Icons with an alpha channel come out of
/// `DrawIconEx` premultiplied (undone here); old icons without alpha take transparency from
/// their AND mask.
pub(crate) fn hicon_to_rgba(hicon: HICON, size: i32) -> Option<Icon> {
    let mut canvas = Canvas::new(size)?;
    canvas.fill(0);
    // SAFETY: `canvas.dc` is a valid memory DC with a DIB selected; `hicon` is a live icon.
    unsafe { DrawIconEx(canvas.dc, 0, 0, hicon, size, size, 0, None, DI_NORMAL) }.ok()?;
    let color = canvas.pixels();
    let has_alpha = color.chunks_exact(4).any(|p| p[3] != 0);
    let mask = if has_alpha {
        None
    } else {
        canvas.fill(0xFF);
        // SAFETY: as above.
        unsafe { DrawIconEx(canvas.dc, 0, 0, hicon, size, size, 0, None, DI_MASK) }.ok()?;
        Some(canvas.pixels())
    };
    let mut rgba = Vec::with_capacity(color.len());
    for (i, p) in color.chunks_exact(4).enumerate() {
        let (b, g, r, a) = (p[0], p[1], p[2], p[3]);
        match &mask {
            None => {
                if a == 0 {
                    rgba.extend_from_slice(&[0, 0, 0, 0]);
                } else {
                    let un = |c: u8| ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8;
                    rgba.extend_from_slice(&[un(r), un(g), un(b), a]);
                }
            }
            Some(m) => {
                // AND mask: white = transparent, black = opaque.
                let transparent = m[i * 4] != 0;
                rgba.extend_from_slice(&[r, g, b, if transparent { 0 } else { 255 }]);
            }
        }
    }
    Some(Icon { width: size as u32, height: size as u32, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notepad_icon_is_32px_and_not_blank() {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let icon = file_icon(&format!("{root}\\System32\\notepad.exe")).expect("notepad has an icon");
        assert_eq!((icon.width, icon.height), (ICON_SIZE, ICON_SIZE));
        assert_eq!(icon.rgba.len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
        assert!(icon.rgba.chunks_exact(4).any(|p| p[3] == 255));
        assert!(icon.rgba.chunks_exact(4).any(|p| p[3] == 0), "corners should be transparent");
    }
}
