//! У WebView2 свой STA и окно ввода. Прозрачный остров не перехватывает клавиатуру.
use smooth_platform::util;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{w, BOOL, HSTRING, Interface, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::{LibraryLoader::GetModuleHandleW, WinRT::*};
use windows::Win32::UI::WindowsAndMessaging::*;

const HOME: PCWSTR = w!("https://chatgpt.com/dots");
static PANEL: AtomicIsize = AtomicIsize::new(0);

pub fn active() -> bool { PANEL.load(Ordering::Acquire) != 0 }

const HEADER: f32 = 48.0;
pub const SIZE: (f32, f32) = (crate::views::island::DOT_WIDTH, 648.0);
static CHANGED: AtomicBool = AtomicBool::new(false);
static HOST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

pub fn changed() -> bool { CHANGED.swap(false, Ordering::AcqRel) }

fn refresh(owner: isize) {
    CHANGED.store(true, Ordering::Release);
    crate::win::nudge(owner);
}

pub fn header(ui: &mut crate::ui::Ui) {
    use crate::{state::Act, ui::g};
    use smooth_core::i18n::tr;
    let mut row = ui.p.area().inset(crate::layout::MARGIN, 0.0).cut_top(HEADER);
    ui.icon_button(row.cut_right(36.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Dot);
    row.cut_left(12.0);
    ui.text("DOT", row.cut_left(42.0), 14.0, 600, ui.c.text);
    if let Ok(host) = HOST.lock() {
        ui.text(&host, row, 13.0, 400, ui.c.dim);
    }
}

fn bounds(x: i32, y: i32, w: i32, h: i32, scale: f32, island_y: f32) -> RECT {
    let ctx = crate::ui::Ctx { apps: 0, monitor: 0, w: w as f32 / scale, h: h as f32 / scale };
    let r = crate::surface::px(crate::overlay::top::bounds(ctx, SIZE, island_y - crate::layout::MARGIN), scale);
    RECT { left: x + r.x as i32, top: y + r.y as i32, right: x + r.right() as i32, bottom: y + r.bottom() as i32 }
}

fn content(r: RECT, scale: f32) -> RECT {
    let edge = (crate::layout::MARGIN * scale).round() as i32;
    RECT { left: r.left + edge, top: r.top + (HEADER * scale).round() as i32,
        right: r.right - edge, bottom: r.bottom - edge }
}

pub fn close() {
    // Отмена до создания HWND не должна открыть чат после ухода в полноэкранный режим.
    let Err(id) = PANEL.compare_exchange(-1, -2, Ordering::AcqRel, Ordering::Acquire) else { return };
    if !matches!(id, 0 | -2) {
        unsafe { let _ = PostMessageW(Some(util::hwnd(id)), WM_CLOSE, WPARAM(0), LPARAM(0)); }
    }
}

pub fn open(m: &util::Monitor, scale: f32, island_y: f32, owner: isize) {
    let r = content(bounds(m.x, m.y, m.w, m.h, scale, island_y), scale);
    if PANEL.compare_exchange(0, -1, Ordering::AcqRel, Ordering::Acquire).is_err() { return; }
    if let Ok(mut host) = HOST.lock() { *host = "chatgpt.com".into(); }
    refresh(owner);
    if std::thread::Builder::new().name("DOT".into()).spawn(move || {
        let result = unsafe {
            RoInitialize(RO_INIT_SINGLETHREADED).map_err(Error::from).and_then(|_| {
                let result = run(r, scale, owner);
                RoUninitialize();
                result
            })
        };
        PANEL.store(0, Ordering::Release);
        refresh(owner);
        if result.is_err() { failed(); }
    }).is_err() {
        PANEL.store(0, Ordering::Release);
        refresh(owner);
        failed();
    }
}

fn failed() {
    unsafe {
        MessageBoxW(None, w!("Не удалось открыть DOT. Проверьте WebView2 и подключение к интернету."), w!("Vela Shell · DOT"), MB_ICONERROR);
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return LRESULT(0);
    }
    DefWindowProcW(h, msg, wp, lp)
}

unsafe fn run(r: RECT, scale: f32, owner: isize) -> Result<()> {
    let inst = GetModuleHandleW(None)?;
    let name = w!("Vela.Dot");
    let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: name,
        hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
    if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
        return Err(windows::core::Error::from_thread().into());
    }
    let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, name, w!("DOT  ·  chatgpt.com"),
        WS_POPUP, r.left, r.top, r.right-r.left, r.bottom-r.top, Some(util::hwnd(owner)), None, Some(inst.into()), None)?;
    if PANEL.compare_exchange(-1, util::id(h), Ordering::AcqRel, Ordering::Acquire).is_err() {
        let _ = DestroyWindow(h);
        return Ok(());
    }
    let radius = (16.0 * scale).round() as i32;
    crate::win::region(util::id(h), &[(0, 0, r.right-r.left, r.bottom-r.top, radius)]);
    let result = chat(h, owner);
    if IsWindow(Some(h)).as_bool() {
        let _ = DestroyWindow(h);
        result
    } else { Ok(()) }
}

unsafe fn chat(h: HWND, owner: isize) -> Result<()> {
    let controller = create(h)?;
    if !IsWindow(Some(h)).as_bool() { controller.Close()?; return Ok(()); }
    controller.cast::<ICoreWebView2Controller4>()?.SetAllowExternalDrop(false)?;
    let view = controller.CoreWebView2()?;
    protect(&view, util::id(h), owner)?;
    let mut r = RECT::default();
    GetClientRect(h, &mut r)?;
    controller.SetBounds(r)?;
    controller.SetIsVisible(true)?;
    view.Navigate(HOME)?;
    let _ = ShowWindow(h, SW_SHOW);
    let _ = SetForegroundWindow(h);
    controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC)?;
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
        if msg.hwnd == h && msg.message == WM_CLOSE { break; }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
        if msg.hwnd == h && matches!(msg.message, WM_MOVE | WM_SIZE | WM_DPICHANGED | WM_WINDOWPOSCHANGED) {
            controller.NotifyParentWindowPositionChanged()?;
            GetClientRect(h, &mut r)?;
            controller.SetBounds(r)?;
        }
    }
    controller.Close()?;
    Ok(())
}

fn origin(url: &str) -> Option<&str> {
    let host = url.strip_prefix("https://")?.split('/').next()?;
    matches!(host, "chatgpt.com" | "auth.openai.com" | "auth0.openai.com" | "accounts.google.com" |
        "login.microsoftonline.com" | "login.live.com" | "appleid.apple.com" | "account.apple.com").then_some(host)
}

fn create(window: HWND) -> webview2_com::Result<ICoreWebView2Controller> {
    let dir = std::env::var_os("LOCALAPPDATA").ok_or(E_POINTER)?;
    let dir = std::path::PathBuf::from(dir).join(r"Vela Shell\Dot");
    let (tx, rx) = std::sync::mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &HSTRING::from(dir.as_os_str()), None, &handler)
                .map_err(Into::into)
        }),
        Box::new(move |hr, env| { hr?; tx.send(env).map_err(|_| E_POINTER.into()) }),
    )?;
    let env = rx.recv().ok().flatten().ok_or(E_POINTER)?;
    let (tx, rx) = std::sync::mpsc::channel();
    let factory = env.clone();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            factory.CreateCoreWebView2Controller(window, &handler).map_err(Into::into)
        }),
        Box::new(move |hr, controller| { hr?; tx.send(controller).map_err(|_| E_POINTER.into()) }),
    )?;
    let controller = rx.recv().ok().flatten().ok_or(E_POINTER)?;
    Ok(controller)
}

unsafe fn protect(view: &ICoreWebView2, id: isize, owner: isize) -> windows::core::Result<()> {
    let settings = view.Settings()?.cast::<ICoreWebView2Settings4>()?;
    settings.SetAreHostObjectsAllowed(false)?;
    settings.SetIsWebMessageEnabled(false)?;
    settings.SetIsPasswordAutosaveEnabled(false)?;
    settings.SetIsGeneralAutofillEnabled(false)?;
    let mut token = 0;
    view.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(move |_, args| {
        if let Some(args) = args {
            let mut uri = PWSTR::null();
            args.Uri(&mut uri)?;
            let url = take_pwstr(uri);
            if let Some(host) = origin(&url) {
                if let Ok(mut label) = HOST.lock() { *label = host.into(); }
                refresh(owner);
                let _ = SetWindowTextW(util::hwnd(id), &HSTRING::from(format!("DOT  ·  {host}")));
            } else {
                args.SetCancel(true)?;
            }
        }
        Ok(())
    })), &mut token)?;
    view.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(|view, args| {
        if let (Some(view), Some(args)) = (view, args) {
            args.SetHandled(true)?;
            let mut uri = PWSTR::null();
            let mut gesture = BOOL::default();
            args.Uri(&mut uri)?;
            let url = take_pwstr(uri);
            args.IsUserInitiated(&mut gesture)?;
            if gesture.as_bool() && origin(&url).is_some() { view.Navigate(&HSTRING::from(url))?; }
        }
        Ok(())
    })), &mut token)?;
    view.cast::<ICoreWebView2_4>()?.add_DownloadStarting(&DownloadStartingEventHandler::create(Box::new(|_, args| {
        if let Some(args) = args { args.SetCancel(true)?; }
        Ok(())
    })), &mut token)?;
    view.cast::<ICoreWebView2_18>()?.add_LaunchingExternalUriScheme(&LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, args| {
        if let Some(args) = args { args.SetCancel(true)?; }
        Ok(())
    })), &mut token)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_chat_and_sign_in_origins() {
        for s in ["https://chatgpt.com/dots", "https://auth.openai.com/log-in", "https://accounts.google.com/"] {
            assert!(origin(s).is_some());
        }
        for s in ["https://chatgpt.com.other.test/", "http://chatgpt.com/", "https://chatgpt.com@evil.test/", "file:///C:/", "https://chatgpt.com:444/"] {
            assert!(origin(s).is_none());
        }
    }

    #[test]
    fn stays_in_island_display() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let r = bounds(-1280, -100, 1280, 720, scale, crate::layout::MARGIN);
            assert!(r.left >= -1280 && r.right <= 0 && r.top > -100 && r.bottom < 620);
            let edge = (crate::layout::MARGIN * scale).round() as i32;
            assert_eq!(r.top, -100 + edge);
            assert!((r.left + r.right + 1280).abs() <= 2);
            let chat = content(r, scale);
            assert_eq!(chat.left - r.left, edge);
            assert_eq!(r.right - chat.right, edge);
            assert_eq!(r.bottom - chat.bottom, edge);
            assert_eq!(chat.top - r.top, (HEADER * scale).round() as i32);
            assert!(chat.bottom > chat.top);
        }
    }
}
