use super::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::*;

mod buttons;
mod draw;
mod geometry;
pub mod home;
pub mod search;
pub use buttons::button;
pub use draw::with_device;
use geometry::{Geometry, scale};
use smooth_compose::{Align, Painter, TextStyle};
use smooth_shapes::{Rect, rect, color::{Color, Palette}};

fn palette(p: &style::Pal) -> Palette {
    let text = draw::color(p.text);
    let dark = draw::color(p.bg).luminance() < text.luminance();
    Palette { text, dim: draw::color(p.dim), ..Palette::new(dark, draw::color(p.accent), 1.0) }
}

fn dpi(h: HWND) -> i32 {
    unsafe { GetDpiForWindow(h) }.max(96) as i32
}

pub fn px(h: HWND, n: i32) -> i32 {
    scale(n, dpi(h))
}

pub fn caption(h: HWND, text: &str) {
    let title = format!("{} · Vela Shell  —  {text}", t!("Кино", "Cinema"));
    unsafe { SetWindowTextW(h, wide(&title).as_ptr()); }
}

pub fn window(class: &[u16]) -> windows::core::Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(null_mut());
        let wc = WNDCLASSW {
            hInstance: instance, lpfnWndProc: Some(procedure), lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW), hIcon: LoadIconW(instance, std::ptr::without_provenance(1)),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 { return Err(windows::core::Error::from_thread()); }
        // До первого показа уточняем масштаб на мониторе, с которого запустили «Кино».
        let place = |dpi| winrust_common::place::centered(scale(1160, dpi), scale(760, dpi));
        let p = place(96);
        let h = CreateWindowExW(0, class.as_ptr(), wide("Vela Shell").as_ptr(), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            p.x, p.y, p.w, p.h, null_mut(), null_mut(), instance, null_mut());
        if h.is_null() { return Err(windows::core::Error::from_thread()); }
        if dpi(h) != 96 {
            let p = place(dpi(h));
            SetWindowPos(h, null_mut(), p.x, p.y, p.w, p.h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        let dark = i32::from(palette(style::pal()).dark);
        DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&dark as *const i32).cast(), 4);
        let bg = style::pal().bg;
        DwmSetWindowAttribute(h, DWMWA_CAPTION_COLOR as u32, (&bg as *const u32).cast(), 4);
        for (id, name) in [(BACK, t!("Назад", "Back")), (REFRESH, t!("Обновить", "Reload")),
                           (101, SERVICES[0].name), (102, SERVICES[1].name), (103, SERVICES[2].name),
                           (RETRY, t!("Повторить", "Try again"))] {
            let flags = WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32 | if id == BACK { WS_DISABLED } else { 0 };
            let b = CreateWindowExW(0, wide("BUTTON").as_ptr(), wide(name).as_ptr(), flags,
                0, 0, 0, 0, h, id as HMENU, instance, null_mut());
            if b.is_null() {
                let error = windows::core::Error::from_thread();
                DestroyWindow(h);
                return Err(error);
            }
            buttons::track(b);
        }
        caption(h, t!("Подключение…", "Connecting…"));
        ShowWindow(h, SW_SHOW);
        UpdateWindow(h);
        Ok(h)
    }
}

pub fn layout(a: &App) {
    unsafe {
        let h = a.window;
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        let full = a.restore.get().is_some();
        let dpi = dpi(h);
        if a.phase.get()==Phase::Library {
            for id in [BACK,REFRESH,101,102,103,RETRY] { ShowWindow(GetDlgItem(h,id),SW_HIDE); }
            home::place(a,r,dpi);
            caption(h,t!("Каталог","Catalog"));
            InvalidateRect(h,null_mut(),0);
            return;
        }
        a.search.place(None,dpi);
        let g = Geometry::new(r.right, r.bottom, dpi);
        let top = if full { 0 } else { g.top };
        let place = |id, rect: RECT, show| {
            let b = GetDlgItem(h, id);
            SetWindowPos(b, null_mut(), rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top,
                SWP_NOZORDER | SWP_NOACTIVATE | if show { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW });
            InvalidateRect(b, null_mut(), 0);
        };
        // Изменение одной высоты окна не требует заново рисовать вкладки.
        let key = Some((r.right, dpi, full, a.service.get()));
        let changed = a.bar.replace(key) != key;
        if changed {
            place(BACK, g.back, !full);
            place(REFRESH, g.refresh, !full);
            for (n, rect) in g.tabs.into_iter().enumerate() {
                place(101 + n as i32, rect, !full);
                let enabled=a.playing.borrow().as_ref().is_none_or(|t|!t.urls[n].is_empty());
                windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(GetDlgItem(h,101+n as i32),enabled.into());
            }
        }
        place(RETRY, g.retry, a.phase.get() == Phase::Unavailable);
        let status = match a.phase.get() {
            Phase::Library=>unreachable!(),
            Phase::Connecting => t!("Подключение…", "Connecting…"),
            Phase::Ready => a.active_host(),
            Phase::Unavailable => t!("Сервис недоступен", "Service unavailable"),
        };
        caption(h, status);
        let _ = a.controller.SetBounds(windows::Win32::Foundation::RECT {
            left: 0, top, right: r.right, bottom: r.bottom.max(top),
        });
        if changed || a.phase.get() != Phase::Ready {
            InvalidateRect(h, &RECT { top: if changed { 0 } else { top }, ..r }, 0);
        }
    }
}

fn background(dc: HDC, area: RECT) {
    unsafe {
        let brush = CreateSolidBrush(style::pal().bg);
        FillRect(dc, &area, brush);
        DeleteObject(brush);
    }
}

fn message(failed: bool, service: sites::Service, attempt: usize) -> (String, Option<String>) {
    let name = service.name;
    if failed {
        let hint = t!("Повторите попытку или выберите другой сервис", "Try again or choose another service");
        return (tf!("Не удалось открыть {name}", "Could not open {name}"), Some(hint.into()));
    }
    let progress = (attempt > 0).then(|| {
        let (n, total) = (attempt + 1, service.hosts.len());
        tf!("Проверяем адрес {n} из {total}", "Checking address {n} of {total}")
    });
    (tf!("Подключаемся к {name}…", "Connecting to {name}…"), progress)
}

fn notice(p: &Painter, app: Option<&App>) {
    let c = palette(style::pal());
    let failed = app.is_some_and(|a| a.phase.get() == Phase::Unavailable);
    let (title, hint) = match app {
        Some(a) => message(failed, SERVICES[a.service.get()], a.attempt.get()),
        None => (t!("Открываем «Кино»…", "Opening Cinema…").into(), None),
    };
    let area = p.area();
    p.fill(area, 0.0, draw::color(style::pal().bg));
    let icon = rect(area.cx() - 24.0, 0.0, 48.0, 48.0);
    p.fill(icon, 14.0, c.well);
    p.icon(if failed { '\u{e774}' } else { '\u{e8b2}' }, icon, 23.0, c.accent);
    draw::caption(p, rect(0.0, 56.0, area.w, 26.0), &title, 18.0, 600, c.text);
    if let Some(hint) = hint {
        draw::caption(p, rect(0.0, 84.0, area.w, 26.0), &hint, 13.0, 400, c.dim);
    }
}

fn bar(p: &Painter, g: &Geometry) {
    let c = palette(style::pal());
    let area = p.area();
    p.fill(area, 0.0, draw::color(style::pal().bg));
    p.fill(draw::bounds(g.track, p.scale), 12.0, c.well);
    p.icon('\u{ea18}', draw::bounds(g.shield, p.scale), 16.0, c.accent);
    if let Some(status) = g.status {
        draw::caption(p, draw::bounds(status, p.scale), t!("Антиреклама", "Ad blocking on"), 12.0, 400, c.dim);
    }
    let line = 1.0 / p.scale;
    p.fill(rect(0.0, area.h - line, area.w, line), 0.0, c.line);
}

pub fn paint(h: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(h, &mut ps);
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        let dpi = dpi(h);
        let g = Geometry::new(r.right, r.bottom, dpi);
        {
            let current = app();
            let app = current.as_deref();
            if let Some(a)=app.filter(|a|a.phase.get()==Phase::Library) {
                draw::paint(dc,r,dpi,|p| home::paint(a,p));
                EndPaint(h,&ps);
                return;
            }
            let show_bar = app.is_some_and(|a| a.restore.get().is_none());
            let top = if show_bar { g.top } else { 0 };
            if ps.rcPaint.bottom > top {
                background(dc, RECT { top: ps.rcPaint.top.max(top), ..ps.rcPaint });
            }
            if show_bar && ps.rcPaint.top < top {
                draw::paint(dc, RECT { bottom: top, ..r }, dpi, |p| bar(p, &g));
            }
            if app.is_none_or(|a| a.phase.get() != Phase::Ready) {
                let failed = app.is_some_and(|a| a.phase.get() == Phase::Unavailable);
                let y = (r.bottom + top) / 2 - scale(if failed { 81 } else { 54 }, dpi);
                let area = RECT { top: y, bottom: y + scale(110, dpi), ..r };
                if ps.rcPaint.top < area.bottom && ps.rcPaint.bottom > area.top {
                    draw::paint(dc, area, dpi, |p| notice(p, app));
                }
            }
        }
        EndPaint(h, &ps);
    }
}

pub fn fullscreen(a: &App, full: bool) {
    unsafe {
        let h = a.window;
        if full == a.restore.get().is_some() { return; }
        let flags = SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE;
        if full {
            let mut saved = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetWindowPlacement(h, &mut saved) == 0 ||
                GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut monitor) == 0 { return; }
            a.restore.set(Some(saved));
            let r = monitor.rcMonitor;
            SetWindowLongW(h, GWL_STYLE, GetWindowLongW(h, GWL_STYLE) & !(WS_OVERLAPPEDWINDOW as i32));
            SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, flags);
        } else if let Some(saved) = a.restore.take() {
            SetWindowLongW(h, GWL_STYLE, GetWindowLongW(h, GWL_STYLE) | WS_OVERLAPPEDWINDOW as i32);
            SetWindowPlacement(h, &saved);
            SetWindowPos(h, null_mut(), 0, 0, 0, 0, flags | SWP_NOMOVE | SWP_NOSIZE);
        }
        layout(a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_uses_custom_colors_even_if_the_base_theme_is_inverted() {
        for (bg, text, dim) in [(0xffffff, 0, 0x535353), (0, 0xffffff, 0xcccccc)] {
            let pal = style::Pal { bg, text, dim, ..*style::pal() };
            let c = palette(&pal);
            assert_eq!(c.dark, bg == 0);
            assert_eq!(c.text, draw::color(text));
            assert_eq!(c.dim, draw::color(dim));
        }
    }

    #[test]
    fn tab_has_smooth_corners_and_neutral_text() {
        use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_SINGLETHREADED};
        unsafe { RoInitialize(RO_INIT_SINGLETHREADED).unwrap(); }
        with_device(|| {
            for dpi in [96, 120, 144, 168, 192] {
                check_tab(dpi);
            }
            Ok(())
        }).unwrap();
        unsafe { RoUninitialize(); }
    }

    fn check_tab(dpi: i32) {
        unsafe {
            let screen = GetDC(null_mut());
            let buffer = winrust_common::backbuf::BackBuffer::new();
            let (w, h) = (scale(84, dpi), scale(30, dpi));
            let dc = buffer.get(screen, w, h);
            ReleaseDC(null_mut(), screen);
            assert!(!dc.is_null());
            draw::paint(dc, RECT { left: 0, top: 0, right: w, bottom: h }, dpi, |p| {
                p.fill(p.area(), 0.0, draw::color(0x292929));
                p.fill(p.area(), 9.5, draw::color(0x474747));
                buttons::tab_label(p, "LordFilm", true, Color::WHITE);
            });
            let mut shades = std::collections::BTreeSet::new();
            let mut ink = 0;
            let mut tinted = 0;
            for y in 0..h {
                for x in 0..w {
                    let [r, g, b, _] = GetPixel(dc, x, y).to_le_bytes();
                    if x < scale(10, dpi) && y < scale(10, dpi) { shades.insert(r); }
                    if r > 100 { ink += 1; }
                    if r != g || g != b { tinted += 1; }
                }
            }
            assert!(ink > 40 && shades.len() > 3 && tinted == 0,
                "{dpi} DPI: pixels {ink}, corner shades {}, colored edges {tinted}", shades.len());
        }
    }

    #[test]
    fn attempt_count_only_appears_while_trying_other_addresses() {
        let service = SERVICES[0];
        let total = service.hosts.len();
        assert!(message(false, service, 0).1.is_none());
        assert!(message(false, service, 1).1.unwrap().contains(&format!("2 из {total}")));
        let (title, help) = message(true, service, total);
        assert!(title.contains(service.name));
        assert!(!help.unwrap().contains("из "));
    }
}
