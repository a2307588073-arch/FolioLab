//! Windows native window polish & input hooks:
//! 1. Windows 11 DWM rounded corners (`DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND`) for all frameless viewports.
//! 2. `WM_CHAR` UTF-16 surrogate pair reassembly via `SetWindowSubclass` so Windows `Win + .` Emoji picker
//!    works natively across every `egui::TextEdit` (working around winit 0.30.13 dropping surrogates split by `WM_KEYUP`).
//! 3. Native Win32 clipboard image (`CF_DIB`) reader so `Ctrl+V` pastes screenshots directly into Markdown editors.

use eframe::egui;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

#[derive(Default)]
struct SurrogateState {
    pending_high: HashMap<isize, u16>,
    assembled_queue: Vec<String>,
}

static SURROGATE_STATE: OnceLock<Mutex<SurrogateState>> = OnceLock::new();

fn surrogate_state() -> &'static Mutex<SurrogateState> {
    SURROGATE_STATE.get_or_init(|| Mutex::new(SurrogateState::default()))
}

/// Pure helper (unit-tested on all platforms): feed a UTF-16 code unit from `WM_CHAR`.
/// Returns `Some(char)` ONLY when a high+low surrogate pair completes (ordinary BMP chars return `None`
/// because winit already delivers them intact — guaranteeing zero duplicate characters!).
pub(crate) fn feed_utf16_unit(pending_high: &mut Option<u16>, unit: u16) -> Option<char> {
    if (0xD800..=0xDBFF).contains(&unit) {
        *pending_high = Some(unit);
        None
    } else if (0xDC00..=0xDFFF).contains(&unit) {
        if let Some(high) = pending_high.take() {
            let code_point =
                0x10000 + (((high as u32 - 0xD800) << 10) | (unit as u32 - 0xDC00));
            char::from_u32(code_point)
        } else {
            None
        }
    } else {
        *pending_high = None;
        None
    }
}

/// Apply native rounded corners + install `Win + .` surrogate hook on any newly created FolioLab HWND,
/// and flush any completed surrogate emojis into `ctx`'s input queue if this viewport is focused.
pub(crate) fn sync_window_and_flush_emojis(ctx: &egui::Context) {
    #[cfg(windows)]
    win_impl::hook_current_thread_windows();

    let focused = ctx.input(|i| i.focused);
    if !focused {
        return;
    }
    let emojis: Vec<String> = {
        let Ok(mut st) = surrogate_state().lock() else {
            return;
        };
        if st.assembled_queue.is_empty() {
            return;
        }
        std::mem::take(&mut st.assembled_queue)
    };
    ctx.input_mut(|i| {
        for s in emojis {
            i.events.push(egui::Event::Text(s));
        }
    });
}

/// Read an image from the OS clipboard (e.g. Win+Shift+S screenshot) and save it as a PNG file
/// inside `media_dir`, returning its saved path. Returns `None` if the clipboard does not hold an image.
pub(crate) fn paste_clipboard_image_to_dir(media_dir: &Path) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        win_impl::read_clipboard_image_and_save(media_dir)
    }
    #[cfg(not(windows))]
    {
        let _ = media_dir;
        None
    }
}

#[cfg(windows)]
mod win_impl {
    use super::{feed_utf16_unit, surrogate_state};
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::Graphics::Gdi::{BITMAPINFOHEADER, BI_BITFIELDS, BI_RGB};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    };
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumThreadWindows, IsWindowVisible, PostMessageW, WM_CHAR, WM_NCDESTROY, WM_PAINT,
    };

    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_ROUND: u32 = 2;
    const SUBCLASS_UID: usize = 0xF011_01AB;
    const CF_DIB: u32 = 8;

    struct HookRegistry {
        hooked: HashSet<isize>,
        last_scan: Option<Instant>,
    }

    static HOOK_REG: OnceLock<Mutex<HookRegistry>> = OnceLock::new();

    fn hook_reg() -> &'static Mutex<HookRegistry> {
        HOOK_REG.get_or_init(|| {
            Mutex::new(HookRegistry {
                hooked: HashSet::new(),
                last_scan: None,
            })
        })
    }

    pub(super) fn hook_current_thread_windows() {
        {
            let Ok(mut reg) = hook_reg().lock() else {
                return;
            };
            if let Some(last) = reg.last_scan {
                if last.elapsed() < Duration::from_millis(180) {
                    return;
                }
            }
            reg.last_scan = Some(Instant::now());
        }
        unsafe {
            let tid = GetCurrentThreadId();
            EnumThreadWindows(tid, Some(enum_window_proc), 0);
        }
    }

    unsafe extern "system" fn enum_window_proc(hwnd: HWND, _lparam: LPARAM) -> BOOL {
        if hwnd.is_null() || IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let key = hwnd as isize;
        let should_hook = {
            let Ok(mut reg) = hook_reg().lock() else {
                return 1;
            };
            reg.hooked.insert(key)
        };
        if should_hook {
            // 1. Native Windows 11 smooth rounded corners on every frameless viewport
            let pref: u32 = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref as *const u32 as *const core::ffi::c_void,
                core::mem::size_of::<u32>() as u32,
            );
            // 2. WM_CHAR surrogate pair hook so Windows `Win + .` emojis never get dropped by winit
            let _ = SetWindowSubclass(hwnd, Some(surrogate_subclass_proc), SUBCLASS_UID, 0);
        }
        1
    }

    unsafe extern "system" fn surrogate_subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        uid_subclass: usize,
        _ref_data: usize,
    ) -> LRESULT {
        let key = hwnd as isize;
        if msg == WM_CHAR {
            let unit = (wparam & 0xFFFF) as u16;
            let assembled = {
                if let Ok(mut st) = surrogate_state().lock() {
                    let mut cur = st.pending_high.get(&key).copied();
                    let ch = feed_utf16_unit(&mut cur, unit);
                    match cur {
                        Some(h) => {
                            st.pending_high.insert(key, h);
                        }
                        None => {
                            st.pending_high.remove(&key);
                        }
                    }
                    if let Some(c) = ch {
                        let mut buf = [0u8; 4];
                        let s = c.encode_utf8(&mut buf).to_owned();
                        st.assembled_queue.push(s);
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            };
            if assembled {
                // Wake up reactive repaint loop immediately so the emoji renders with 0ms latency
                let _ = PostMessageW(hwnd, WM_PAINT, 0, 0);
            }
        } else if msg == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(hwnd, Some(surrogate_subclass_proc), uid_subclass);
            if let Ok(mut reg) = hook_reg().lock() {
                reg.hooked.remove(&key);
            }
            if let Ok(mut st) = surrogate_state().lock() {
                st.pending_high.remove(&key);
            }
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }

    pub(super) fn read_clipboard_image_and_save(media_dir: &Path) -> Option<PathBuf> {
        unsafe {
            if IsClipboardFormatAvailable(CF_DIB) == 0 {
                return None;
            }
            if OpenClipboard(core::ptr::null_mut()) == 0 {
                return None;
            }
            let result = (|| -> Option<PathBuf> {
                let handle = GetClipboardData(CF_DIB);
                if handle.is_null() {
                    return None;
                }
                let size = GlobalSize(handle);
                if size < core::mem::size_of::<BITMAPINFOHEADER>() {
                    return None;
                }
                let ptr = GlobalLock(handle) as *const u8;
                if ptr.is_null() {
                    return None;
                }
                let bytes = core::slice::from_raw_parts(ptr, size).to_vec();
                GlobalUnlock(handle);

                let rgba = decode_dib_to_rgba(&bytes)?;
                let _ = std::fs::create_dir_all(media_dir);
                let out_path = media_dir.join(format!("paste_{}.png", uuid::Uuid::new_v4()));
                rgba.save(&out_path).ok()?;
                Some(out_path)
            })();
            CloseClipboard();
            result
        }
    }

    fn decode_dib_to_rgba(bytes: &[u8]) -> Option<image::RgbaImage> {
        if bytes.len() < core::mem::size_of::<BITMAPINFOHEADER>() {
            return None;
        }
        let header: BITMAPINFOHEADER =
            unsafe { core::ptr::read_unaligned(bytes.as_ptr() as *const BITMAPINFOHEADER) };
        let header_size = header.biSize as usize;
        if header_size < 40 || header_size > bytes.len() {
            return None;
        }
        let width = header.biWidth;
        let height_raw = header.biHeight;
        if width <= 0 || height_raw == 0 || width > 8192 || height_raw.abs() > 8192 {
            return None;
        }
        let w = width as u32;
        let h = height_raw.unsigned_abs();
        let top_down = height_raw < 0;
        let bpp = header.biBitCount;
        let comp = header.biCompression;
        if !matches!(bpp, 24 | 32) || (comp != BI_RGB && comp != BI_BITFIELDS) {
            return None;
        }
        let mask_bytes = if comp == BI_BITFIELDS && header_size == 40 {
            12usize
        } else {
            0usize
        };
        let pixel_offset = header_size + mask_bytes;
        let stride = ((w as usize * (bpp as usize / 8) + 3) / 4) * 4;
        if pixel_offset + stride * h as usize > bytes.len() {
            return None;
        }
        let pixels = &bytes[pixel_offset..];
        let mut img = image::RgbaImage::new(w, h);
        let mut any_non_zero_alpha = false;
        for y in 0..h {
            let src_y = if top_down { y } else { h - 1 - y } as usize;
            let row = &pixels[src_y * stride..];
            for x in 0..w {
                let off = x as usize * (bpp as usize / 8);
                let b = row[off];
                let g = row[off + 1];
                let r = row[off + 2];
                let a = if bpp == 32 {
                    let av = row[off + 3];
                    if av != 0 {
                        any_non_zero_alpha = true;
                    }
                    av
                } else {
                    255
                };
                img.put_pixel(x, y, image::Rgba([r, g, b, a]));
            }
        }
        // Windows screenshots often fill the alpha channel with 0 in BI_RGB 32-bit DIBs.
        if bpp == 32 && !any_non_zero_alpha {
            for p in img.pixels_mut() {
                p.0[3] = 255;
            }
        }
        Some(img)
    }
}

#[cfg(test)]
mod tests {
    use super::feed_utf16_unit;

    #[test]
    fn reassembles_utf16_surrogate_pair_emojis_without_duplicating_bmp() {
        let mut high = None;
        // Normal ASCII & CJK BMP chars return None (handled by winit)
        assert_eq!(feed_utf16_unit(&mut high, 'A' as u16), None);
        assert_eq!(feed_utf16_unit(&mut high, '好' as u16), None);
        assert_eq!(feed_utf16_unit(&mut high, '★' as u16), None);

        // 😀 U+1F600 -> 0xD83D, 0xDE00
        assert_eq!(feed_utf16_unit(&mut high, 0xD83D), None);
        assert_eq!(feed_utf16_unit(&mut high, 0xDE00), Some('😀'));
        assert_eq!(high, None);

        // 🎉 U+1F389 -> 0xD83C, 0xDF89
        assert_eq!(feed_utf16_unit(&mut high, 0xD83C), None);
        assert_eq!(feed_utf16_unit(&mut high, 0xDF89), Some('🎉'));

        // Orphan high surrogate cleared by next BMP char
        assert_eq!(feed_utf16_unit(&mut high, 0xD83D), None);
        assert_eq!(feed_utf16_unit(&mut high, 'x' as u16), None);
        assert_eq!(feed_utf16_unit(&mut high, 0xDE00), None);
    }
}
