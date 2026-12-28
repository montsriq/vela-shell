#![windows_subsystem = "windows"]

#[macro_use]
extern crate winrust_common;

mod sites;
mod catalog;
mod progress;
mod playback;
mod ui;
mod web;

use sites::SERVICES;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::ptr::null_mut;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::core::{HSTRING, Interface};
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_SINGLETHREADED};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::Win32::UI::HiDpi::*;
use winrust_common::style;

const NEXT: u32 = WM_APP + 1;
const LOADED: u32 = WM_APP + 2;
const RECORD: usize = 2;
const TIMEOUT: usize = 1;
const BACK: i32 = 10;
const REFRESH: i32 = 11;
const RETRY: i32 = 12;

#[derive(Clone, Copy, PartialEq)]
enum Phase { Library, Connecting, Ready, Unavailable }

impl Phase {
    fn switch(self, active: usize, next: usize) -> bool {
        active != next || self == Self::Unavailable
    }

    fn lost_page(self, current: u64, failed: u64, cancelled: bool) -> bool {
        self == Self::Ready && current == failed && !cancelled
    }
}

struct App {
    home: RefCell<ui::home::Screen>,
    search: ui::search::Search,
    playing: RefCell<Option<catalog::Title>>,
    window: HWND,
    controller: ICoreWebView2Controller,
    view: ICoreWebView2_8,
    service: Cell<usize>,
    before_selection: Cell<Option<usize>>,
    attempt: Cell<usize>,
    serial: Cell<usize>,
    navigation: Cell<u64>,
    phase: Cell<Phase>,
    restore: Cell<Option<WINDOWPLACEMENT>>,
    bar: Cell<Option<(i32, i32, bool, usize)>>,
}

thread_local! { static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) }; }

fn app() -> Option<Rc<App>> {
    APP.with_borrow(Clone::clone)
}

fn with_app(f: impl FnOnce(&App)) {
    if let Some(a) = app() { f(&a); }
}

fn close_view() -> bool {
    let Some(a) = APP.take() else { return false };
    progress::clear();
    unsafe { let _ = a.controller.Close(); }
    true
}

fn preference() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir)
        .join(r"Vela Shell\cinema-service.txt")
}

fn preferred() -> usize {
    std::fs::read_to_string(preference()).ok().and_then(|s| s.trim().parse().ok())
        .filter(|&i| i < SERVICES.len()).unwrap_or(0)
}

impl App {
    fn open(&self, service: usize, attempt: usize) {
        let target = self.playing.borrow().as_ref().map(|t| t.urls[service].clone());
        if target.as_ref().is_some_and(String::is_empty) { return; }
        progress::clear();
        self.serial.set(self.serial.get().wrapping_add(1));
        if attempt==0 {self.prepare_resume(service);}
        self.service.set(service);
        self.attempt.set(attempt);
        self.navigation.set(0);
        unsafe {
            KillTimer(self.window, TIMEOUT);
            let _ = self.view.SetIsMuted(true);
            let _ = self.view.Stop();
            let _ = self.controller.SetIsVisible(false);
            let url = match target {
                Some(link) => (attempt==0 && SERVICES[service].inside(&link)).then_some(link),
                None => SERVICES[service].address(attempt),
            };
            if let Some(url) = url {
                self.phase.set(Phase::Connecting);
                SetTimer(self.window, TIMEOUT, 15000, None);
                if self.view.Navigate(&HSTRING::from(url)).is_err() { self.advance(); }
            } else {
                self.phase.set(Phase::Unavailable);
            }
        }
        self.update_back();
        ui::layout(self);
    }

    fn probing(&self, id: u64) -> bool {
        self.navigation.get() == id && self.phase.get() == Phase::Connecting
    }

    fn advance(&self) {
        unsafe {
            PostMessageW(self.window, NEXT, self.serial.get(),0);
        }
    }

    fn checked(&self, id: u64, ok: bool) {
        if !self.probing(id) { return; }
        if !ok { self.advance(); return; }
        self.phase.set(Phase::Ready);
        unsafe {
            KillTimer(self.window, TIMEOUT);
            SetTimer(self.window,RECORD,1800,None);
            let _ = self.view.SetIsMuted(false);
            let _ = self.controller.SetIsVisible(true);
        }
        self.update_back();
        ui::layout(self);
        let index = self.service.get();
        if sites::remember(self.before_selection.take(), preferred(), index) {
            if style::write_atomic_bytes(&preference(), &[b'0' + index as u8]).is_err() {
                ui::caption(self.window, t!("Не удалось сохранить выбор", "Could not save your selection"));
            }
        }
    }

    fn command(&self, id: i32) {
        match id {
            101..=103 if self.phase.get().switch(self.service.get(), (id - 101) as usize) => {
                self.before_selection.set(Some(preferred()));
                self.open((id - 101) as usize, 0);
            }
            BACK => self.back_to_library(),
            REFRESH if self.phase.get()==Phase::Ready => {
                progress::clear();
                self.prepare_resume(self.service.get());
                if unsafe { self.view.Reload() }.is_err() { self.open(self.service.get(),0); }
            }
            REFRESH | RETRY => self.open(self.service.get(), 0),
            _ => {}
        }
    }
}

unsafe extern "system" fn procedure(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if let Some(a) = app() {
            if let Some(result)=ui::home::message(&a,msg,wp,lp) { return result; }
        }
        match msg {
            WM_SIZE => with_app(ui::layout),
            WM_GETMINMAXINFO => {
                (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: ui::px(h, 440), y: ui::px(h, 320) };
            }
            WM_DPICHANGED => {
                let r = *(lp as *const RECT);
                SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER);
            }
            WM_PAINT => ui::paint(h),
            WM_ERASEBKGND => return 1,
            WM_DRAWITEM => return ui::button(h, lp),
            WM_COMMAND if wp >> 16 == 0 => with_app(|a| a.command(wp as i32)),
            WM_TIMER if wp == TIMEOUT => with_app(|a| {
                if a.phase.get() == Phase::Connecting { a.advance(); }
            }),
            WM_TIMER if wp == RECORD => with_app(|a| {
                if a.phase.get()==Phase::Ready { progress::poll(&a.view,a.navigation.get()); }
            }),
            NEXT => with_app(|a| {
                if a.phase.get() == Phase::Connecting && wp == a.serial.get() {
                    a.open(a.service.get(),a.attempt.get()+1);
                }
            }),
            WM_DESTROY => {
                if close_view() { PostQuitMessage(0); }
            }
            _ => return DefWindowProcW(h, msg, wp, lp),
        }
        0
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn run() -> webview2_com::Result<()> {
    unsafe {
        let class = wide("Vela.Cinema");
        let old = FindWindowW(class.as_ptr(), null_mut());
        if !old.is_null() {
            if IsIconic(old) != 0 { ShowWindow(old, SW_RESTORE); }
            SetForegroundWindow(old);
            return Ok(());
        }
        ui::with_device(|| {
            let h = ui::window(&class)?;
            let result = show(h);
            if IsWindow(h) != 0 {
                close_view();
                DestroyWindow(h);
            }
            result
        })
    }
}

fn show(h: HWND) -> webview2_com::Result<()> {
    unsafe {
        let controller = web::create(h);
        // Пока WebView2 обрабатывает сообщения при запуске, пользователь может закрыть окно.
        if IsWindow(h) == 0 { return Ok(()); }
        let controller = controller?;
        let view = controller.CoreWebView2()?.cast::<ICoreWebView2_8>()?;
        progress::observe(&view)?;
        APP.set(Some(Rc::new(App {
            home:RefCell::new(ui::home::Screen::new(h)), search:ui::search::Search::new(h)?,
            playing:RefCell::new(None),
            serial:Cell::new(0),
            window: h, controller, view, service: Cell::new(0), before_selection: Cell::new(None), attempt: Cell::new(0),
            phase: Cell::new(Phase::Library), navigation: Cell::new(0), restore: Cell::new(None), bar: Cell::new(None),
        })));
        with_app(ui::layout);
        let mut msg = MSG::default();
        while winrust_common::msg::next(&mut msg) {
            if ui::home::key(h,&msg) { continue; }
            if IsDialogMessageW(h, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        windows::core::HRESULT(msg.wParam as i32).ok()?;
    }
    Ok(())
}

fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let init = RoInitialize(RO_INIT_SINGLETHREADED);
        let ready = init.is_ok();
        if let Err(e) = init.map_err(webview2_com::Error::from).and_then(|_| run()) {
            if !matches!(e, webview2_com::Error::TaskCanceled) {
                let text = t!("Не удалось запустить окно «Кино» или встроенный браузер.",
                    "Could not start the Cinema window or the embedded browser.");
                MessageBoxW(null_mut(), wide(&format!("{text}\n{e}")).as_ptr(), wide("Vela Shell").as_ptr(), MB_ICONERROR);
            }
        }
        if ready { RoUninitialize(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_switch_keeps_playback_and_allows_retry_after_failure() {
        assert!(!Phase::Ready.switch(0, 0));
        assert!(!Phase::Connecting.switch(2, 2));
        assert!(Phase::Unavailable.switch(1, 1));
        assert!(Phase::Ready.switch(1, 2));
    }

    #[test]
    fn only_a_current_failed_navigation_should_replace_the_catalog() {
        assert!(Phase::Ready.lost_page(9, 9, false));
        assert!(!Phase::Ready.lost_page(9, 8, false));
        assert!(!Phase::Ready.lost_page(9, 9, true));
        assert!(!Phase::Connecting.lost_page(9, 9, false));
    }
}
