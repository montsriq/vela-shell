//! У WebView2 свой STA и окно ввода. Прозрачный остров не перехватывает клавиатуру.
use smooth_platform::util;
use std::sync::atomic::{AtomicIsize, Ordering};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{w, BOOL, HSTRING, Interface, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::{LibraryLoader::GetModuleHandleW, WinRT::*};
use windows::Win32::UI::WindowsAndMessaging::*;

const HOME: PCWSTR = w!("https://chatgpt.com/dots");
static PANEL: AtomicIsize = AtomicIsize::new(0);

pub fn active() -> bool { PANEL.load(Ordering::Acquire) != 0 }

fn bounds(x: i32, y: i32, w: i32, h: i32, scale: f32, island_y: f32) -> RECT {
    let px = |n: f32| (n * scale).round() as i32;
    let width = px(crate::views::island::DOT_WIDTH).min(w - 2 * px(crate::layout::MARGIN)) & !1;
    let left = x + (w - width) / 2;
    let top = y + px(island_y + 38.0 + crate::layout::MARGIN);
    RECT { left, top, right: left + width, bottom: (top + px(648.0)).min(y + h - px(8.0)) }
}

pub fn close() {
    let id = PANEL.load(Ordering::Acquire);
    if !matches!(id, 0 | -1) {
        unsafe { let _ = PostMessageW(Some(util::hwnd(id)), WM_CLOSE, WPARAM(0), LPARAM(0)); }
    }
}

pub fn open(m: &util::Monitor, scale: f32, island_y: f32) {
    let r = bounds(m.x, m.y, m.w, m.h, scale, island_y);
    if let Err(id) = PANEL.compare_exchange(0, -1, Ordering::AcqRel, Ordering::Acquire) {
        if id != -1 { unsafe { let _ = SetForegroundWindow(util::hwnd(id)); } }
        return;
    }
    if std::thread::Builder::new().name("DOT".into()).spawn(move || {
        let result = unsafe {
            RoInitialize(RO_INIT_SINGLETHREADED).map_err(Error::from).and_then(|_| {
                let result = run(r);
                RoUninitialize();
                result
            })
        };
        PANEL.store(0, Ordering::Release);
        if result.is_err() { failed(); }
    }).is_err() {
        PANEL.store(0, Ordering::Release);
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

unsafe fn run(r: RECT) -> Result<()> {
    let inst = GetModuleHandleW(None)?;
    let name = w!("Vela.Dot");
    let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: name,
        hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
    if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
        return Err(windows::core::Error::from_thread().into());
    }
    let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, name, w!("DOT  ·  chatgpt.com"),
        WS_POPUP | WS_CAPTION | WS_SYSMENU, r.left, r.top, r.right-r.left, r.bottom-r.top, None, None, Some(inst.into()), None)?;
    PANEL.store(util::id(h), Ordering::Release);
    let dark = BOOL::from(util::system_look().dark);
    let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, (&dark as *const BOOL).cast(), size_of::<BOOL>() as u32);
    let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, (&DWMWCP_ROUND as *const DWM_WINDOW_CORNER_PREFERENCE).cast(), 4);
    let result = chat(h);
    if IsWindow(Some(h)).as_bool() {
        let _ = DestroyWindow(h);
        result
    } else { Ok(()) }
}

unsafe fn chat(h: HWND) -> Result<()> {
    let controller = create(h)?;
    controller.cast::<ICoreWebView2Controller4>()?.SetAllowExternalDrop(false)?;
    let view = controller.CoreWebView2()?;
    protect(&view, util::id(h))?;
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

unsafe fn protect(view: &ICoreWebView2, id: isize) -> windows::core::Result<()> {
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
            assert_eq!(r.left + r.right, -1280);
        }
    }
}
