use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass};

pub(super) fn track(b: HWND) {
    unsafe { SetWindowSubclass(b, Some(hover), 1, 0); }
}

// У BS_OWNERDRAW наведение не всегда приходит в ODS_HOTLIGHT.
unsafe extern "system" fn hover(b: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, hot: usize) -> LRESULT {
    unsafe {
        match msg {
            WM_MOUSEMOVE if hot == 0 => {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE, hwndTrack: b, dwHoverTime: 0 };
                if TrackMouseEvent(&mut t) != 0 {
                    SetWindowSubclass(b, Some(hover), id, 1);
                    InvalidateRect(b, null_mut(), 0);
                }
            }
            WM_MOUSELEAVE | WM_ENABLE | WM_SHOWWINDOW if hot != 0 => {
                SetWindowSubclass(b, Some(hover), id, 0);
                InvalidateRect(b, null_mut(), 0);
            }
            WM_NCDESTROY => { RemoveWindowSubclass(b, Some(hover), id); }
            _ => {}
        }
        DefSubclassProc(b, msg, wp, lp)
    }
}

pub fn button(h: HWND, lp: LPARAM) -> LRESULT {
    let d = unsafe { &*(lp as *const DRAWITEMSTRUCT) };
    let id = d.CtlID as i32;
    if !matches!(id, BACK | REFRESH | RETRY | 101..=103) { return 0; }
    let active = app().is_some_and(|a| id == a.service.get() as i32 + 101);
    let disabled = d.itemState & ODS_DISABLED != 0;
    let focus = !disabled && d.itemState & (ODS_FOCUS | ODS_NOFOCUSRECT) == ODS_FOCUS;
    let pressed = d.itemState & ODS_SELECTED != 0;
    let mut over = 0;
    unsafe { GetWindowSubclass(d.hwndItem, Some(hover), 1, &mut over); }
    let hot = !disabled && (over != 0 || pressed || d.itemState & ODS_HOTLIGHT != 0);
    let dpi = dpi(h);
    let mut client = RECT::default();
    unsafe { GetClientRect(h, &mut client); }
    let g = Geometry::new(client.right, client.bottom, dpi);
    draw::paint(d.hDC, d.rcItem, dpi, |p| {
        let c = palette(style::pal());
        let r = p.area();
        p.fill(r, 0.0, draw::color(style::pal().bg));
        let tab = matches!(id, 101..=103);
        let radius = if tab { 9.5 } else { 12.0 };
        if tab {
            // Продолжаем фон всей группы под дочерним окном, включая внешние углы.
            let cell = draw::bounds(g.tabs[(id - 101) as usize], p.scale);
            p.fill(draw::bounds(g.track, p.scale).offset(-cell.x, -cell.y), 12.0, c.well);
        }
        if active { p.fill(r, radius, c.raised); }
        if id == RETRY { p.fill(r, radius, c.accent); }
        if hot { p.fill(r, radius, c.text.alpha(if pressed { 0.14 } else { 0.07 })); }
        let color = match id {
            _ if disabled => c.faint,
            RETRY => c.on_accent,
            _ if tab && !active && !hot && !focus => c.dim,
            _ => c.text,
        };
        match id {
            BACK => p.icon('\u{e72b}', r, 16.0, color),
            REFRESH => p.icon('\u{e72c}', r, 16.0, color),
            RETRY => draw::caption(p, r, t!("Повторить", "Try again"), 13.0, 600, color),
            _ => tab_label(p, SERVICES[(id - 101) as usize].name, active, color),
        }
        if focus { p.stroke(r, radius, 2.0, if id == RETRY { c.text } else { c.accent }); }
    });
    1
}

pub(super) fn tab_label(p: &Painter, name: &str, active: bool, color: Color) {
    draw::caption(p, p.area().inset(4.0, 0.0), name, 12.5, if active { 600 } else { 400 }, color);
}
