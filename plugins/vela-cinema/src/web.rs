use super::*;
use webview2_com::*;
use windows::core::{w, BOOL, Interface, PCWSTR, PWSTR, HSTRING};
use windows::Win32::Foundation::{E_POINTER, HWND as Handle};

fn css_color(color: u32) -> String {
    format!("#{:06x}", color.swap_bytes() >> 8)
}

fn document_script() -> String {
    let p = style::pal();
    let [bg, panel, hover, text, dim, accent, line] =
        [p.bg, p.hover, p.active, p.text, p.dim, p.accent, p.line].map(css_color);
    let face: String = style::ui_face().chars()
        .filter(|c| c.is_alphanumeric() || " .-_".contains(*c)).collect();
    let css = include_str!("catalog.css");
    let js = include_str!("clean.js");
    format!("({js})(`html[data-vela]{{
        --vela-bg:{bg}; --vela-panel:{panel}; --vela-hover:{hover}; --vela-text:{text};
        --vela-dim:{dim}; --vela-accent:{accent}; --vela-line:{line}; --vela-font:'{face}',sans-serif;
    }}\n{css}`)")
}

impl App {
    pub fn active_host(&self) -> &'static str {
        let service = SERVICES[self.service.get()];
        let mut uri = PWSTR::null();
        unsafe {
            if self.view.Source(&mut uri).is_ok() {
                if let Some(host) = service.host(&take_pwstr(uri)) { return host; }
            }
        }
        service.name
    }

    pub fn can_go_back(&self) -> bool {
        if self.phase.get() != Phase::Ready { return false; }
        unsafe {
            let mut can = BOOL::default();
            let mut uri = PWSTR::null();
            self.view.CanGoBack(&mut can).is_ok() && can.as_bool() && self.view.Source(&mut uri).is_ok()
                && SERVICES[self.service.get()].inside(&take_pwstr(uri))
        }
    }

    pub fn update_back(&self) {
        unsafe {
            windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(
                GetDlgItem(self.window, BACK), self.can_go_back().into());
        }
    }
}

pub fn create(window: HWND) -> webview2_com::Result<ICoreWebView2Controller> {
    let dir = std::env::var_os("LOCALAPPDATA").ok_or(E_POINTER)?;
    let dir = std::path::PathBuf::from(dir).join(r"Vela Shell\Cinema");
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
            factory.CreateCoreWebView2Controller(Handle(window), &handler).map_err(Into::into)
        }),
        Box::new(move |hr, controller| { hr?; tx.send(controller).map_err(|_| E_POINTER.into()) }),
    )?;
    let controller = rx.recv().ok().flatten().ok_or(E_POINTER)?;
    let view = unsafe {
        controller.cast::<ICoreWebView2Controller4>()?.SetAllowExternalDrop(false)?;
        controller.SetIsVisible(false)?;
        controller.CoreWebView2()?
    };
    protect(&view, env)?;
    events(&view)?;
    AddScriptToExecuteOnDocumentCreatedCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            view.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(document_script()), &handler).map_err(Into::into)
        }),
        Box::new(|hr, _| hr),
    )?;
    Ok(controller)
}

fn protect(view: &ICoreWebView2, env: ICoreWebView2Environment) -> windows::core::Result<()> {
    unsafe {
        let settings = view.Settings()?.cast::<ICoreWebView2Settings4>()?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetIsWebMessageEnabled(false)?;
        settings.SetAreDefaultScriptDialogsEnabled(false)?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetIsPasswordAutosaveEnabled(false)?;
        settings.SetIsGeneralAutofillEnabled(false)?;
        let mut token = 0;
        view.add_PermissionRequested(&PermissionRequestedEventHandler::create(Box::new(|_, args| {
            if let Some(args) = args { args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?; }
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
        view.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(|view, args| {
            if let (Some(view), Some(args)) = (view, args) {
                args.SetHandled(true)?;
                let mut uri = PWSTR::null();
                let mut gesture = BOOL::default();
                args.Uri(&mut uri)?;
                let uri = take_pwstr(uri);
                args.IsUserInitiated(&mut gesture)?;
                if gesture.as_bool() && current().allows(&uri) {
                    view.Navigate(&HSTRING::from(uri))?;
                }
            }
            Ok(())
        })), &mut token)?;
        view.cast::<ICoreWebView2_22>()?.AddWebResourceRequestedFilterWithRequestSourceKinds(
            w!("http*://*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
        )?;
        view.add_WebResourceRequested(&WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let mut uri = PWSTR::null();
                args.Request()?.Uri(&mut uri)?;
                if sites::blocked(&take_pwstr(uri)) {
                    args.SetResponse(&env.CreateWebResourceResponse(None, 403, w!("Blocked"), w!("Cache-Control: no-store"))?)?;
                }
            }
            Ok(())
        })), &mut token)?;
    }
    Ok(())
}

fn current() -> sites::Service {
    SERVICES[app().map_or(0, |a| a.service.get())]
}

fn events(view: &ICoreWebView2) -> windows::core::Result<()> {
    unsafe {
        let mut token = 0;
        view.add_HistoryChanged(&HistoryChangedEventHandler::create(Box::new(|_, _| {
            with_app(|a| {
                a.update_back();
                if a.phase.get() == Phase::Ready { ui::caption(a.window, a.active_host()); }
            });
            Ok(())
        })), &mut token)?;
        view.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(|_, args| {
            if let Some(args) = args {
                let mut uri = PWSTR::null();
                let mut id = 0;
                args.Uri(&mut uri)?;
                let uri = take_pwstr(uri);
                args.NavigationId(&mut id)?;
                if !current().allows(&uri) {
                    args.SetCancel(true)?;
                } else {
                    with_app(|a| a.navigation.set(id));
                }
            }
            Ok(())
        })), &mut token)?;
        view.cast::<ICoreWebView2_2>()?.add_DOMContentLoaded(&DOMContentLoadedEventHandler::create(Box::new(|view, args| {
            if let (Some(view), Some(args)) = (view, args) {
                let mut id = 0;
                args.NavigationId(&mut id)?;
                if !app().is_some_and(|a| a.probing(id)) { return Ok(()); }
                let check = w!("(() => {
                    const status = performance.getEntriesByType('navigation')[0]?.responseStatus;
                    return status >= 200 && status < 300 && document.links.length > 4
                        && /lordfilm|лордфильм|zetflix|зетфликс|zona|зона/i.test(document.title)
                        && !!document.querySelector('input, img, picture');
                })()");
                view.ExecuteScript(check, &ExecuteScriptCompletedHandler::create(Box::new(move |hr, result| {
                    with_app(|a| a.checked(id, hr.is_ok() && result == "true"));
                    Ok(())
                })))?;
            }
            Ok(())
        })), &mut token)?;
        view.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(|_, args| {
            if let Some(args) = args {
                let mut id = 0;
                let mut ok = BOOL::default();
                let mut status = 0;
                args.NavigationId(&mut id)?;
                args.IsSuccess(&mut ok)?;
                args.cast::<ICoreWebView2NavigationCompletedEventArgs2>()?.HttpStatusCode(&mut status)?;
                if !ok.as_bool() || status >= 400 {
                    let mut reason = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                    args.WebErrorStatus(&mut reason)?;
                    let cancelled = reason == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED;
                    with_app(|a| {
                        if a.phase.get().lost_page(a.navigation.get(), id, cancelled) {
                            let service = a.service.get();
                            ui::fullscreen(a, false);
                            a.open(service, SERVICES[service].hosts.len());
                        } else {
                            a.checked(id, false);
                        }
                    });
                }
            }
            Ok(())
        })), &mut token)?;
        view.add_ContainsFullScreenElementChanged(&ContainsFullScreenElementChangedEventHandler::create(Box::new(|view, _| {
            if let Some(view) = view {
                let mut full = BOOL::default();
                view.ContainsFullScreenElement(&mut full)?;
                with_app(|a| ui::fullscreen(a, full.as_bool()));
            }
            Ok(())
        })), &mut token)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn colors_follow_the_windows_palette() {
        assert_eq!(super::css_color(0x00345678), "#785634");
    }
}
