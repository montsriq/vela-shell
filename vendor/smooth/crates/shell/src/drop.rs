//! Files and text dragged onto the bar from other programs.
use crate::win::{push, Ev};
use smooth_platform::clipboard;
use smooth_platform::util::hwnd;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::*;

// Прямоугольник в координатах окна нужен до возврата эффекта источнику OLE.
pub type Zone = Rc<Cell<Option<(smooth_core::Rect, bool)>>>;

#[derive(Default)]
pub struct Shelf {
    pub files: Vec<String>,
    pub over: bool,
}

impl Shelf {
    pub fn add(&mut self, files: Vec<String>) {
        self.over = false;
        let mut seen: std::collections::HashSet<_> = self.files.iter().cloned().collect();
        self.files.extend(files.into_iter().filter(|p| !p.is_empty() && seen.insert(p.clone())));
    }

    pub fn finish(&mut self, copied: bool) {
        self.over = false;
        if copied { self.files.clear(); }
    }
}

#[implement(IDropTarget)]
struct Target {
    win: isize,
    zone: Zone,
    can_shelve: Cell<bool>,
    /// Whether there is anything we can keep in what is being dragged.
    good: Cell<bool>,
    /// Draws the dragged picture under the pointer, as Explorer does.
    helper: Option<IDropTargetHelper>,
}

fn format(cf: CLIPBOARD_FORMAT) -> FORMATETC {
    FORMATETC { cfFormat: cf.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 }
}
fn files(d: &IDataObject, shelf: bool) -> Vec<String> {
    unsafe {
        let Ok(mut m) = d.GetData(&format(CF_HDROP)) else { return vec![] };
        let mut v = Vec::new();
        if m.tymed == TYMED_HGLOBAL.0 as u32 {
            let drop = HDROP(m.u.hGlobal.0);
            v = clipboard::dropped(drop);
            // Не подтверждаем частичное добавление, если сработал лимит буфера.
            if shelf && v.len() != DragQueryFileW(drop, u32::MAX, None) as usize { v.clear(); }
        }
        ReleaseStgMedium(&mut m);
        v
    }
}
fn text(d: &IDataObject) -> Option<String> {
    unsafe {
        let mut m = d.GetData(&format(CF_UNICODETEXT)).ok()?;
        let s = if m.tymed == TYMED_HGLOBAL.0 as u32 { clipboard::text_in(m.u.hGlobal) } else { None };
        ReleaseStgMedium(&mut m);
        s
    }
}

impl Target {
    fn over(&self, pt: &POINTL) -> (i32, i32) {
        let mut p = POINT { x: pt.x, y: pt.y };
        unsafe {
            let _ = ScreenToClient(hwnd(self.win), &mut p);
        }
        (p.x, p.y)
    }
    fn shelf(&self, pt: &POINTL) -> Option<bool> {
        let (r, enabled) = self.zone.get()?;
        let (x, y) = self.over(pt);
        r.contains(x as f32, y as f32).then_some(enabled && self.can_shelve.get())
    }
    fn effect(&self, pt: &POINTL) -> DROPEFFECT {
        if self.good.get() && self.shelf(pt) != Some(false) {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT_NONE
        }
    }
}
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let external = !crate::take::OURS.load(Relaxed);
            let has = |f| external && d.as_ref().is_some_and(|d| d.QueryGetData(&format(f)).is_ok());
            let files = has(CF_HDROP);
            self.can_shelve.set(files && (*out).contains(DROPEFFECT_COPY));
            let ok = files || has(CF_UNICODETEXT);
            self.good.set(ok);
            *out = self.effect(pt);
            if let (Some(h), Some(d)) = (&self.helper, d.as_ref()) {
                let _ = h.DragEnter(hwnd(self.win), d, &POINT { x: pt.x, y: pt.y }, *out);
            }
        }
        if self.good.get() {
            push(Ev::Drag(self.win, Some(self.over(pt)), self.shelf(pt) == Some(true)));
        }
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            *out = self.effect(pt);
            if let Some(h) = &self.helper {
                let _ = h.DragOver(&POINT { x: pt.x, y: pt.y }, *out);
            }
        }
        if self.good.get() {
            push(Ev::Drag(self.win, Some(self.over(pt)), self.shelf(pt) == Some(true)));
        }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        if let Some(h) = &self.helper {
            unsafe {
                let _ = h.DragLeave();
            }
        }
        if self.good.get() {
            push(Ev::Drag(self.win, None, false));
        }
        Ok(())
    }
    fn Drop(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        let shelf = self.shelf(pt);
        unsafe { *out = self.effect(pt) };
        if shelf == Some(false) {
            return self.DragLeave();
        }
        if let Some(d) = d.as_ref().filter(|_| self.good.get()) {
            if let Some(h) = &self.helper {
                unsafe {
                    let _ = h.Drop(d, &POINT { x: pt.x, y: pt.y }, *out);
                }
            }
            let f = files(d, shelf.is_some());
            let t = if f.is_empty() && shelf.is_none() { text(d) } else { None };
            if shelf.is_some() && f.is_empty() { unsafe { *out = DROPEFFECT_NONE }; }
            push(Ev::Drop(f, t, shelf.is_some()));
        }
        Ok(())
    }
}

/// Let things be dropped on a window.
pub fn accept(win: isize, zone: Zone) {
    unsafe {
        let helper = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok();
        let t: IDropTarget = Target { win, zone, can_shelve: Cell::new(false), good: Cell::new(false), helper }.into();
        let _ = RegisterDragDrop(hwnd(win), &t);
    }
}
pub fn refuse(win: isize) {
    unsafe {
        let _ = RevokeDragDrop(hwnd(win));
    }
}

#[test]
fn shelf_round_trips_two_shell_files_and_rejects_move_or_disabled() -> Result<()> {
    let paths = ["Cargo.toml", "src/main.rs"].map(|p| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(p).to_string_lossy().replace('/', "\\"));
    let zone = Zone::default();
    let rect = smooth_core::rect(10.0, 10.0, 300.0, 38.0);
    let pt = POINTL { x: 30, y: 20 };
    unsafe {
        OleInitialize(None)?;
        let test = || -> Result<()> {
            let data = crate::take::files(&paths)?;
            let t: IDropTarget = Target {
                win: 0, zone: zone.clone(), can_shelve: Cell::new(false), good: Cell::new(false), helper: None,
            }.into();
            for (enabled, mut effect) in [(false, DROPEFFECT_COPY), (true, DROPEFFECT_MOVE), (true, DROPEFFECT_COPY)] {
                let accept = enabled && effect == DROPEFFECT_COPY;
                zone.set(Some((rect, enabled)));
                t.DragEnter(&data, MODIFIERKEYS_FLAGS(0), pt, &mut effect)?;
                assert_eq!(effect, if accept { DROPEFFECT_COPY } else { DROPEFFECT_NONE });
                assert!(matches!(crate::win::next(), Some(Ev::Drag(_, Some(_), good)) if good == accept));
                t.Drop(&data, MODIFIERKEYS_FLAGS(0), pt, &mut effect)?;
                if accept {
                    let Some(Ev::Drop(incoming, None, true)) = crate::win::next() else { panic!("Полка не получила файлы") };
                    let mut shelf = Shelf::default();
                    shelf.add(incoming);
                    let outgoing = crate::take::files(&shelf.files)?;
                    assert_eq!(files(&outgoing, false), paths);
                    shelf.finish(false);
                    assert_eq!(shelf.files, paths);
                    shelf.finish(true);
                    assert!(shelf.files.is_empty());
                    assert!(paths.iter().all(|p| std::path::Path::new(p).is_file()));
                } else {
                    assert!(matches!(crate::win::next(), Some(Ev::Drag(_, None, false))));
                }
                assert!(crate::win::next().is_none());
            }
            Ok(())
        };
        let result = test();
        OleUninitialize();
        result
    }
}
