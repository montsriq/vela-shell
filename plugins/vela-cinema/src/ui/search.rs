use crate::wide;
use std::cell::Cell;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{EM_LIMITTEXT, EM_SETMARGINS, EM_SETSEL};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use winrust_common::style;

pub const SEARCH: i32 = 21;
pub const SEARCH_OK: i32 = 22;
pub const SEARCH_CANCEL: i32 = 23;
pub const SEARCH_TAB: i32 = 24;
const LIMIT: usize = 90;

pub struct Search {
    edit: HWND,
    font: Cell<(i32, HFONT)>,
    bounds: Cell<Option<(i32, i32, i32, i32)>>,
}

impl Search {
    pub fn new(parent: HWND) -> windows::core::Result<Self> {
        unsafe {
            let edit = CreateWindowExW(0, wide("EDIT").as_ptr(), null_mut(),
                WS_CHILD | WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, 0, 0, 0,
                parent, SEARCH as HMENU, GetModuleHandleW(null_mut()), null_mut());
            if edit.is_null() { return Err(windows::core::Error::from_thread()); }
            if SetWindowSubclass(edit, Some(keys), 1, 0) == 0 {
                let error = windows::core::Error::from_thread();
                DestroyWindow(edit);
                return Err(error);
            }
            SendMessageW(edit, EM_LIMITTEXT, LIMIT, 0);
            Ok(Self { edit, font: Cell::new((0, null_mut())), bounds: Cell::new(None) })
        }
    }

    pub fn place(&self, area: Option<RECT>, dpi: i32) {
        unsafe {
            let Some(r) = area.filter(|r| r.right > r.left && r.bottom > r.top) else {
                if self.bounds.take().is_some() {
                    if GetFocus() == self.edit { SetFocus(GetParent(self.edit)); }
                    ShowWindow(self.edit, SW_HIDE);
                }
                return;
            };
            let bounds = (r.left, r.top, r.right - r.left, r.bottom - r.top);
            if self.font.get().0 != dpi {
                let font = CreateFontW(-((14 * dpi + 48) / 96), 0, 0, 0, FW_NORMAL as i32, 0, 0, 0,
                    DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, wide(style::ui_face()).as_ptr());
                if !font.is_null() {
                    let (_, old) = self.font.replace((dpi, font));
                    SendMessageW(self.edit, WM_SETFONT, font as usize, 1);
                    SendMessageW(self.edit, EM_SETMARGINS, (EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize, 0);
                    if !old.is_null() { DeleteObject(old); }
                }
            }
            if self.bounds.get() != Some(bounds) {
                let (x, y, w, h) = bounds;
                if SetWindowPos(self.edit, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW) != 0 {
                    self.bounds.set(Some(bounds));
                }
            }
        }
    }

    pub fn focus(&self) {
        if self.bounds.get().is_some() { unsafe { SetFocus(self.edit); } }
    }

    pub fn set(&self, text: &str) {
        if self.text() == text { return }
        unsafe {
            SetWindowTextW(self.edit, field_text(text).as_ptr());
            SendMessageW(self.edit, EM_SETSEL, LIMIT, LIMIT as isize);
        }
    }

    pub fn text(&self) -> String {
        let mut buf = [0; LIMIT + 1];
        let n = unsafe { GetWindowTextW(self.edit, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..n as usize])
    }

    pub fn color(&self, dc: HDC) -> LRESULT {
        let p = style::pal();
        unsafe {
            SetTextColor(dc, p.text);
            SetBkColor(dc, p.hover);
            SetDCBrushColor(dc, p.hover);
            GetStockObject(DC_BRUSH) as LRESULT
        }
    }
}

impl Drop for Search {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.edit) != 0 { DestroyWindow(self.edit); }
            let (_, font) = self.font.get();
            if !font.is_null() { DeleteObject(font); }
        }
    }
}

// EM_LIMITTEXT не ограничивает установку текста через WM_SETTEXT.
fn field_text(text: &str) -> Vec<u16> {
    let mut buf = Vec::with_capacity(LIMIT + 1);
    for ch in text.chars() {
        if matches!(ch, '\0' | '\n' | '\r') || buf.len() + ch.len_utf16() > LIMIT { break }
        buf.extend_from_slice(ch.encode_utf16(&mut [0; 2]));
    }
    buf.push(0);
    buf
}

fn command(key: u16, composing: bool) -> Option<i32> {
    if composing { return None }
    match key {
        VK_RETURN => Some(SEARCH_OK),
        VK_ESCAPE => Some(SEARCH_CANCEL),
        VK_TAB => Some(SEARCH_TAB),
        _ => None,
    }
}

unsafe extern "system" fn keys(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, ime: usize) -> LRESULT {
    unsafe {
        match msg {
            // Иначе IsDialogMessageW перехватит Enter, Esc и Tab до WM_KEYDOWN.
            WM_GETDLGCODE => return DefSubclassProc(h, msg, wp, lp) | DLGC_WANTALLKEYS as isize,
            WM_IME_STARTCOMPOSITION => { SetWindowSubclass(h, Some(keys), id, 1); }
            WM_IME_ENDCOMPOSITION | WM_KILLFOCUS => { SetWindowSubclass(h, Some(keys), id, 0); }
            WM_KEYDOWN => {
                if let Some(cmd) = command(wp as u16, ime != 0) {
                    if lp & (1 << 30) == 0 { PostMessageW(GetParent(h), WM_COMMAND, cmd as usize, 0); }
                    return 0;
                }
            }
            WM_CHAR if command(wp as u16, ime != 0).is_some() => return 0,
            WM_CHAR if wp == 1 && ime == 0 => return SendMessageW(h, EM_SETSEL, 0, -1),
            WM_NCDESTROY => { RemoveWindowSubclass(h, Some(keys), id); }
            _ => {}
        }
        DefSubclassProc(h, msg, wp, lp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_to_one_line_without_splitting_surrogate_pairs() {
        assert_eq!(field_text("Дюна\r\nфильм"), wide("Дюна"));
        assert_eq!(field_text("星空\0дальше"), wide("星空"));
        let prefix = "ю".repeat(89);
        assert_eq!(field_text(&format!("{prefix}🎬")), wide(&prefix));
        assert_eq!(field_text(&"🎬".repeat(46)), wide(&"🎬".repeat(45)));
    }

    #[test]
    fn leaves_composition_and_native_editing_to_windows() {
        for (key, id) in [(VK_RETURN, SEARCH_OK), (VK_ESCAPE, SEARCH_CANCEL), (VK_TAB, SEARCH_TAB)] {
            assert_eq!(command(key, false), Some(id));
            assert_eq!(command(key, true), None);
        }
        assert_eq!(command(VK_V, false), None);
        assert_eq!(command(VK_BACK, false), None);
    }
}
