//! One frame of the window: the picture behind, the view, the header, the sidebar, the caption buttons and what floats on top.

use super::cache::SURFACE;
use super::popups::{paint_bar, paint_pick};
use super::rows::paint_rows;
use super::*;

pub(crate) unsafe fn paint(hwnd: HWND) {
    unsafe {
        refresh_fonts();
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        let (cw, ch) = (rc.right, rc.bottom);
        let mem = CreateCompatibleDC(dc);
        let bmp = SURFACE.with(|c| match c.get() {
            Some((bmp, w, h)) if (w, h) == (cw, ch) => bmp,
            _ => {
                if let Some((old, ..)) = c.get() {
                    DeleteObject(old as _);
                }
                let bmp = glass::dib(dc, cw.max(1), ch.max(1)).map_or(null_mut(), |b| b.0);
                c.set(Some((bmp, cw, ch)));
                bmp
            }
        });
        let old = SelectObject(mem, bmp);
        let t = theme();
        let (monitor, hz) = frame::display_clock(hwnd);
        fx::FX.with_borrow_mut(|f| f.begin(hz));
        let has = |id: i32| !GetDlgItem(hwnd, id).is_null();
        let (searching, app_search) = (has(sidebar::NAV_SEARCH), has(APP_SEARCH));
        APP.with_borrow(|a| {
            let p = |v: i32| v * a.dpi / 96;
            glass::backdrop(mem, cw, ch, &t, a.dpi);
            let view = RECT { left: p(SIDE) + 1, top: p(HEAD), right: cw, bottom: ch };
            let target = a.scroll.min(view_max(a, cw, ch));
            let (scroll, come) = fx::FX.with_borrow_mut(|f| (f.scroll(p(target)), fx::ease_out(f.appear())));
            // the view comes in a little from below; no highlight while the rows move under the pointer
            let hover = a.hover.filter(|_| scroll == p(target));
            let scroll = scroll - ((1.0 - come) * p(14) as f32) as i32;
            fx::FX.with_borrow_mut(|f| f.painted_scroll = scroll);
            let mut ink = Ink::new(view, come);
            let saved = SaveDC(mem);
            IntersectClipRect(mem, view.left, view.top, view.right, view.bottom);
            if a.home {
                overview::paint(mem, a, &t, cw, ch, scroll, &mut ink);
            } else if a.page == SECURITY_PAGE && security::is_home() {
                security::paint_home(mem, a, &t, cw, ch, scroll);
            } else {
                paint_rows(mem, a, t, view, scroll, hover, &mut ink);
            }
            RestoreDC(mem, saved);
            glass::fade(mem, view, 1.0 - come);
            (ink.clip, ink.alpha) = (rc, 1.0);
            paint_header(mem, a, &t, cw, app_search, &mut ink);
            sidebar::paint(mem, a, &t, ch, searching, &mut ink);
            if let Some(r) = chrome::thumb_rect(a, cw, ch) {
                let k = if a.thumb.is_some() { 0.5 } else { 0.25 };
                glass::with_canvas(mem, |g| glass::fill_rounded_on(g, r, t.fg, k, if t.square { 0 } else { r.right - r.left }));
            }
            chrome::paint_buttons(mem, a, &t, cw, IsZoomed(hwnd) != 0, &mut ink);
            ink.flush(mem, rc, a);
            paint_bar(mem, a, &t, cw, ch);
            paint_pick(mem, a, &t, cw, ch);
        });
        BitBlt(dc, 0, 0, cw, ch, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
        DeleteDC(mem);
        EndPaint(hwnd, &ps);
        // the next frame, at the display's own rate, only while something moves
        let moving = fx::FX.with_borrow(|f| f.moving());
        frame::set_animating(hwnd, monitor, hz, moving);
        if !moving {
            fx::FX.with_borrow_mut(|f| f.idle());
        }
    }
}

/// The strip above the page: its title and, under it, what the page is about (the names of its sections).
unsafe fn paint_header(mem: HDC, a: &App, t: &Theme, cw: i32, app_search: bool, ink: &mut Ink) {
    let p = |v: i32| v * a.dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let (mut l, r) = col(cw, a.dpi);
    let mut right = r;
    let Some(pg) = a.pages.get(a.page) else { return };
    unsafe {
        if show_back(a) {
            let (b, lit) = (back_rect(cw, a.dpi), fx::FX.with_borrow_mut(|f| f.back()));
            glass::with_canvas(mem, |g| glass::field(g, b, t, rd(36), lit));
            ink.icon(13.0, "\u{E72B}", b, t.fg, DT_CENTER);
            l = b.right + p(12);
        }
        if !a.home && a.page == APPS_PAGE && app_search {
            let (box_r, ed) = search_rect(cw, a.dpi);
            right = box_r.left - p(12);
            glass::with_canvas(mem, |g| {
                glass::field(g, box_r, t, rd(16), 0.0);
                glass::fill_rounded_on(g, inset(box_r, 1), t.card, 1.0, rd(16) - 2); // the solid colour of the edit control in it
            });
            ink.icon(14.0, "\u{E721}", RECT { right: ed.left, ..box_r }, t.dim, DT_CENTER);
        }
        let (name, sub) = if a.home {
            (overview::title().to_string(), overview::subtitle())
        } else if a.page == SECURITY_PAGE && security::is_home() {
            (pg.title.clone(), security::subtitle().to_string())
        } else {
            let heads: Vec<&str> = pg.rows.iter().filter_map(|r| if let Row::Header(s) = r { Some(s.as_str()) } else { None }).filter(|s| *s != pg.title).collect();
            (if a.page == SECURITY_PAGE { security::page_title() } else { pg.title.clone() }, heads.join(" • "))
        };
        // the title ends before the caption buttons, the line under it runs below them
        ink.bold(25.0, &name, RECT { left: l, top: p(18), right: right.min(chrome::title_right(cw, a.dpi)), bottom: p(56) }, t.fg, DT_LEFT);
        ink.body(13.5, &sub, RECT { left: l, top: p(56), right, bottom: p(78) }, t.dim, DT_LEFT);
    }
}

#[cfg(test)]
#[test]
#[ignore = "Замер отрисовки в памяти без изменения рабочего стола"]
fn measure_overview_frames() {
    use windows_sys::Win32::Graphics::GdiPlus::{GdiplusStartup, GdiplusStartupInput, GdiplusShutdown};
    unsafe {
        let mut token = 0;
        let mut input: GdiplusStartupInput = std::mem::zeroed();
        input.GdiplusVersion = 1;
        assert_eq!(GdiplusStartup(&mut token, &input, null_mut()), 0);
        let pg = pages();
        APP.with_borrow_mut(|a| (a.pages, a.dpi, a.home) = (pg, 96, true));
        overview::read_display();
        for dpi in [96, 144] {
            let (cw, ch) = (1010 * dpi / 96, 740 * dpi / 96);
            APP.with_borrow_mut(|a| {
                a.dpi = dpi;
                a.mono = !winrust_common::style::style().mono();
            });
            refresh_fonts();
            let mem = CreateCompatibleDC(null_mut());
            assert!(!mem.is_null());
            let (bmp, _) = glass::dib(mem, cw, ch).unwrap();
            let old = SelectObject(mem, bmp);
            let mut timings = Vec::new();
            let mut chunks = [0; 4];
            for frame in 0..132 {
                let t0 = std::time::Instant::now();
                let t = theme();
                fx::FX.with_borrow_mut(|f| f.begin(120));
                APP.with_borrow_mut(|a| a.hover = Some(frame / 10 % 10));
                APP.with_borrow(|a| {
                    let rc = RECT { left: 0, top: 0, right: cw, bottom: ch };
                    glass::backdrop(mem, cw, ch, &t, dpi);
                    let t1 = std::time::Instant::now();
                    let mut ink = Ink::new(rc, 1.0);
                    overview::paint(mem, a, &t, cw, ch, 0, &mut ink);
                    let t2 = std::time::Instant::now();
                    paint_header(mem, a, &t, cw, false, &mut ink);
                    sidebar::paint(mem, a, &t, ch, false, &mut ink);
                    chrome::paint_buttons(mem, a, &t, cw, false, &mut ink);
                    let t3 = std::time::Instant::now();
                    ink.flush(mem, rc, a);
                    if frame >= 12 {
                        for (i,d) in [t1 - t0, t2 - t1, t3 - t2, t3.elapsed()].iter().enumerate() { chunks[i] += d.as_micros(); }
                    }
                });
                GdiFlush();
                if frame >= 12 { timings.push(t0.elapsed().as_micros()); }
            }
            timings.sort_unstable();
            println!("backdrop, overview, fixed, ink: {:?}", chunks.map(|x| x/120));
            println!("{cw}x{ch}: p50={} us p95={} us max={} us", timings[59], timings[113], timings[119]);
            SelectObject(mem, old);
            DeleteObject(bmp);
            DeleteDC(mem);
        }
        GdiplusShutdown(token);
    }
}
