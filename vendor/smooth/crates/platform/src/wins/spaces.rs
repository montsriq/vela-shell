use super::*;
use smooth_core::spaces::Slot;

fn area(monitor: isize) -> Option<Rect> {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(HMONITOR(monitor as _), &mut i).as_bool().then(|| from(i.rcWork)) }
}

// Проверяем владельца повторно: пока открыто меню, Windows может переиспользовать HWND.
fn eligible(win: &Win) -> bool {
    let w = hwnd(win.hwnd);
    win.pid != std::process::id() && pid(w) == win.pid && on_taskbar(w)
        && fullscreen(win.hwnd).is_none() && class(w) != "#32770"
}

fn frame(w: HWND) -> Option<(Rect, Rect)> {
    unsafe {
        let mut r = RECT::default();
        GetWindowRect(w, &mut r).ok()?;
        let mut q = RECT::default();
        if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_err() { q = r; }
        Some((from(r), from(q)))
    }
}

pub fn capture(win: &Win, app: String, screen: usize) -> Option<Slot> {
    if win.minimized || !eligible(win) { return None; }
    let (_, seen) = frame(hwnd(win.hwnd))?;
    Slot::capture(app, screen, area(win.monitor)?, seen, maximized_on(win.hwnd, win.monitor))
}

pub fn place(win: &Win, monitor: isize, slot: &Slot) -> bool {
    let Some(work) = area(monitor) else { return false };
    if !eligible(win) { return false; }
    let zoom = maximized_on(win.hwnd, win.monitor);
    if slot.max && zoom && monitor == win.monitor { return true; }
    let seen = slot.bounds(work);
    let mut place = seen;
    if slot.max {
        // Не теряем исходный размер окна при снятии разворачивания.
        if let Some(l) = landing(win.hwnd, work.cx() as i32, work.cy() as i32) { place = l.place; }
    } else if !win.minimized && !zoom {
        if let Some((r, q)) = frame(hwnd(win.hwnd)) {
            place = rect(seen.x + r.x - q.x, seen.y + r.y - q.y, seen.w + r.w - q.w, seen.h + r.h - q.h);
        }
    }
    move_to(win.hwnd, &Landing { monitor, seen, place, maximized: slot.max })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{process::Command, thread::sleep};

    #[test]
    #[ignore = "Показывает собственное тестовое окно на двух мониторах"]
    fn restore_two_displays() {
        if std::env::var_os("VELA_TEST_WINDOW").is_some() {
            unsafe {
                let w = CreateWindowExW(WS_EX_APPWINDOW, w!("Static"), w!("Vela · QA"),WS_OVERLAPPEDWINDOW,
                    150,150,480,300,None,None,None,None).unwrap();
                let _ = ShowWindow(w,SW_SHOWNOACTIVATE);
                let mut msg = MSG::default();
                let deadline = Instant::now() + Duration::from_secs(8);
                while IsWindow(Some(w)).as_bool() && Instant::now() < deadline {
                    while PeekMessageW(&mut msg,None,0,0,PM_REMOVE).as_bool() {
                        DispatchMessageW(&msg);
                    }
                    sleep(Duration::from_millis(5));
                }
            }
            return;
        }
        let mut monitors = crate::util::monitors();
        monitors.sort_by_key(|m| (m.x,m.y));
        assert!(monitors.len() >= 2);
        let mut child = Command::new(std::env::current_exe().unwrap()).env("VELA_TEST_WINDOW","1")
            .args(["--ignored","--exact","wins::spaces::tests::restore_two_displays"]).spawn().unwrap();
        let lister = Lister::default();
        let find = || lister.list().into_iter().find(|w| w.pid == child.id() && w.title == "Vela · QA");
        let mut window = (0..40).find_map(|_| { sleep(Duration::from_millis(50)); find() }).unwrap();
        let original = window.monitor;
        let target = monitors.iter().find(|m| m.id != original).unwrap().id;
        let slot = capture(&window,"qa".into(),0).unwrap();
        for screen in [target,original] {
            assert!(place(&window,screen,&slot));
            sleep(Duration::from_millis(350));
            window = find().unwrap();
            assert_eq!(window.monitor,screen);
            let (_,actual) = frame(hwnd(window.hwnd)).unwrap();
            let expected = slot.bounds(area(screen).unwrap());
            for delta in [actual.x-expected.x, actual.y-expected.y, actual.w-expected.w, actual.h-expected.h] {
                assert!(delta.abs() <= 2., "frame {actual:?} expected {expected:?}");
            }
        }
        close(window.hwnd);
        assert!(child.wait().unwrap().success());
    }
}
