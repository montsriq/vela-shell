//! Обычное окно с настоящим Overlay. Нет App, хуков, фоновых служб и диспетчера системных действий.
use crate::overlay::{Overlay, Panel, Shown, Slot};
use crate::state::*;
use crate::{render, views};
use smooth_compose::Gfx;
use smooth_platform::util::{self, Monitor};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TRACKMOUSEEVENT, TME_LEAVE};
use windows::Win32::UI::WindowsAndMessaging::*;

const MOUSE_LEAVE: u32 = 0x02A3;

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_ACTIVATE && w.0 & 0xffff == 0 {
        let _ = PostMessageW(Some(h), MOUSE_LEAVE, WPARAM(0), LPARAM(0));
    }
    if m == WM_DESTROY {
        PostQuitMessage(0);
        return LRESULT(0);
    }
    DefWindowProcW(h, m, w, l)
}

fn key(k: usize) -> Act {
    match k {
        27 => Act::Close,
        49 => Act::Toggle(What::Start),
        50 => Act::Toggle(What::Quick(Quick::Main)),
        51 => Act::Toggle(What::Home),
        52 => Act::Toggle(What::Switcher),
        53 => Act::Toggle(What::Settings(Page::Tools)),
        54..=57 => Act::Card([Card::Codex, Card::Media, Card::Time, Card::Notifications][k - 54]),
        _ => Act::None,
    }
}

fn action(st: &mut State, shown: &mut Shown, act: Act) -> u32 {
    match act {
        Act::Card(_) if st.cfg.general.top_monitor == "off" => return 0,
        Act::Card(card) => {
            st.top_card = Some(card);
            if shown.panel.take().is_none() { return views::topic::TOP; }
        }
        Act::Toggle(ref what) if shown.panel.as_ref().is_some_and(|p| p.what == *what) => shown.panel = None,
        Act::Open(what) | Act::Toggle(what) => {
            st.top_card = None;
            shown.panel = Some(Panel { what, monitor: 1, from: Default::default() });
        }
        Act::Close => {
            st.top_card = None;
            shown.panel = None;
        }
        Act::Set(f) => {
            f(&mut st.cfg);
            st.cfg.repair();
            st.refresh_badges();
            if !st.cfg.general.top_shelf { st.shelf.finish(true); }
            if !st.cfg.general.top_briefs { st.brief = None; }
        }
        Act::Shelf => st.top_card = Some(views::island::preferred(st)),
        Act::ClearShelf => st.shelf.finish(true),
        Act::Tab(t) => st.tab = t,
        Act::NoteDismiss(id) => {
            st.dismiss_notes(&[id]);
            st.refresh_badges();
        }
        Act::AppNotesClear(ids) => {
            st.dismiss_notes(&ids);
            st.refresh_badges();
            shown.panel = None;
        }
        Act::Media(smooth_platform::media::Cmd::Toggle) => {
            if let Some(t) = st.track.as_mut() { t.playing ^= true; }
        }
        Act::Focus | Act::Timer(_) => {
            let total = if let Act::Timer(n) = act { n } else { st.cfg.home.focus_minutes * 60 };
            if !(1..=86400).contains(&total) { return 0; }
            st.timer = Some(Timer { total, ends: Instant::now() + Duration::from_secs(total as u64), paused: None, focus: matches!(act, Act::Focus) });
        }
        Act::TimerPause => if let Some(t) = &mut st.timer {
            match t.paused.take() {
                Some(left) => t.ends = Instant::now() + left,
                None => t.paused = Some(t.left()),
            }
        },
        Act::TimerStop => st.timer = None,
        _ => return 0,
    }
    views::topic::ALL
}

fn preview_state(light: bool) -> State {
    let mut st = render::demo(!light, None, None);
    st.code = None;
    st.now = util::local_now();
    render::pick(&mut st, "island-codex");
    st.top_card = None;
    st
}

pub fn run(bench: bool, light: bool, live: bool) -> Result<()> {
    let start = Instant::now();
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let hi = GetModuleHandleW(None)?;
        let name = w!("VelaPreview");
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: name, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
        if RegisterClassW(&wc) == 0 { return Err(Error::from_thread()); }
        let title = w!("Vela Shell   ·   Предпросмотр   |   F1 Пуск    F2 Быстрые настройки    F3 Обзор    F4 Окна    F5 Инструменты    F6–F9 Остров    Esc Свернуть");
        let width = 1260.min(GetSystemMetrics(SM_CXSCREEN) - 48);
        let height = 840.min(GetSystemMetrics(SM_CYSCREEN) - 96);
        let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP, name, title, WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX, CW_USEDEFAULT, CW_USEDEFAULT, width, height, None, None, Some(hi.into()), None)?;
        let mut r = RECT::default();
        GetClientRect(h, &mut r)?;
        let scale = (GetDpiForWindow(h) as f32 / 96.0).min(r.right as f32 / 960.0).min(r.bottom as f32 / 690.0);
        let monitor = Monitor { id: 1, primary: true, x: 0, y: 0, w: r.right, h: r.bottom, scale, name: String::new() };
        let mut st = preview_state(light);
        st.look = util::system_look();
        st.look.dark = !light;
        if bench { st.cfg.general.language = smooth_core::config::Lang::En; }
        let carousel = std::env::args().any(|a| a == "carousel");
        if carousel {
            st.cfg.general.carousel = true;
            st.cfg.general.top_line = true;
            st.selected = 0;
            st.wins = smooth_platform::wins::Lister::default().list();
            st.switch = st.wins.iter().map(|w| w.hwnd).collect();
        }
        let dot = !bench && std::env::args().skip(1).eq(["--preview", "dot"]);
        if dot { st.top_card = Some(Card::Time); }
        if live { st.codex = None; }
        let mut motion = crate::app::App::appearance(&mut st);
        let mut shown = Shown::default();
        if carousel { action(&mut st, &mut shown, key(52)); }
        let gfx = Gfx::new()?;
        let (link, rx) = crate::jobs::Link::new(util::id(h));
        let mut status = live.then(|| crate::codex::watch(link.post(crate::jobs::Msg::Codex))).flatten();
        let loader = crate::jobs::Loader::new(&link);
        let load = |st: &State| {
            for k in st.wanted.borrow_mut().drain() {
                if st.icons.borrow_mut().insert(k.clone(), None).is_none() { loader.load(k); }
            }
        };
        let mut view = Overlay::inside(&gfx, &st, &monitor, util::id(h), 0)?;
        view.top_here = true;
        view.refresh(&st, motion, &shown, views::topic::ALL)?;
        load(&st);
        if !bench { let _ = ShowWindow(h, SW_SHOWNORMAL); }
        let mut hover = None;
        let mut tracking = false;
        let mut focus = None;
        let mut beat = Instant::now();
        let mut samples = vec![];
        let ready = start.elapsed().as_micros();
        if SetTimer(Some(h), 1, if bench { 320 } else { 1000 }, None) == 0 { return Err(Error::from_thread()); }
        loop {
            let mut msg = MSG::default();
            let received = GetMessageW(&mut msg, None, 0, 0).0;
            if received < 0 { return Err(Error::from_thread()); }
            if received == 0 { break; }
            let mut act = Act::None;
            let mut dirty = 0;
            let mut sample = false;
            if msg.hwnd == h {
                match msg.message {
                    crate::win::WAKE => {
                        link.awake();
                        for item in rx.try_iter() {
                            match item {
                                crate::jobs::Msg::Icon(k, pixels) => {
                                    let i = pixels.map(|p| smooth_compose::Bitmap::new(p.w, p.h, p.bgra));
                                    st.icons.borrow_mut().insert(k, i);
                                    dirty |= views::topic::ICONS;
                                }
                                crate::jobs::Msg::Codex(update) if status.is_some() => {
                                    st.codex = update.filter(|(_, until)| *until > crate::codex::utc_now()).map(|(card, _)| card);
                                    dirty |= views::topic::TOP;
                                }
                                _ => {}
                            }
                        }
                    }
                    WM_KEYDOWN if matches!(msg.wParam.0, 9 | 37 | 39) && shown.panel.as_ref().is_some_and(|p| p.what == What::Switcher) => {
                        let back = msg.wParam.0 == 37 || msg.wParam.0 == 9 && util::pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT);
                        st.step_window(if back { -1 } else { 1 }, motion, true);
                        dirty |= views::topic::VIEW;
                        SetTimer(Some(h), 2, 10, None);
                    }
                    WM_TIMER if msg.wParam.0 == 2 => {
                        dirty |= views::topic::VIEW;
                        if st.slide.settled(Instant::now()) { let _ = KillTimer(Some(h), 2); }
                    }
                    WM_KEYDOWN if msg.wParam.0 == 9 => {
                        view.with(&st, motion, Slot::Sheet, |cx, v| {
                            let order = v.page.order();
                            let next = focus.and_then(|p| order.iter().position(|x| *x == p)).map_or(0, |i| i + 1);
                            focus = order.get(next).or_else(|| order.first()).copied();
                            v.page.focus(cx, &v.what, focus)
                        }).transpose()?;
                    }
                    WM_KEYDOWN if msg.wParam.0 == 27 => act = Act::Close,
                    MOUSE_LEAVE => {
                        tracking = false;
                        if let Some((s, _)) = hover.take() { view.with(&st, motion, s, |cx, v| v.page.hover(cx, None)).transpose()?; }
                        if st.top_card.take().is_some() { dirty |= views::topic::TOP; }
                    }
                    WM_KEYDOWN if (112..=120).contains(&msg.wParam.0) => act = key(msg.wParam.0 - 63),
                    WM_CHAR if shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Switcher | What::Start)) => {
                        let switcher = shown.panel.as_ref().is_some_and(|p| p.what == What::Switcher);
                        let field = if switcher { Field::Filter } else { Field::Search };
                        let mut q = st.draft(field).to_owned();
                        match char::from_u32(msg.wParam.0 as u32) {
                            Some('\u{8}') => { q.pop(); }
                            Some(c) if !c.is_control() && q.len() < 256 => q.push(c),
                            _ => continue,
                        }
                        st.drafts.insert(field, smooth_core::edit::TextBox::new(&q));
                        if switcher {
                            let all: Vec<_> = st.wins.iter().map(|w| w.hwnd).filter(|h| !carousel || smooth_platform::wins::exists(*h)).collect();
                            st.filter_windows(&all);
                            dirty |= views::topic::VIEW | views::topic::EDIT;
                        } else {
                            st.field = Some(Field::Search);
                            st.selected = 0;
                            st.results = crate::search::results(&st, &q);
                            dirty |= views::topic::SEARCH;
                        }
                    }
                    WM_MOUSEMOVE | WM_LBUTTONUP | WM_RBUTTONUP => {
                        let (x, y) = view.point(msg.lParam.0 as i16 as i32, (msg.lParam.0 >> 16) as i16 as i32);
                        let hit = view.hit(&st, x, y);
                        if msg.message == WM_MOUSEMOVE {
                            if !tracking {
                                let mut req = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                                tracking = TrackMouseEvent(&mut req).is_ok();
                            }
                            if hover != hit {
                                if let Some((s, _)) = hover { view.with(&st, motion, s, |cx, v| v.page.hover(cx, None)).transpose()?; }
                                if let Some((s, p)) = hit { view.with(&st, motion, s, |cx, v| v.page.hover(cx, p)).transpose()?; }
                                hover = hit;
                            }
                            if let Some((Slot::Top, Some(p))) = hit {
                                if !crate::dot::active() && st.top_card.is_none() {
                                    if let Some((spot, _)) = view.spot(Slot::Top, p).filter(|(s, _)| matches!(s.act, Act::Card(c) if c == views::island::preferred(&st))) {
                                        act = spot.act.clone();
                                    }
                                }
                            } else if hit.is_none() && st.top_card.is_some() {
                                act = Act::Close;
                            }
                        } else if let Some((s, Some(p))) = hit {
                            if let Some((spot, _)) = view.spot(s, p) {
                                act = if msg.message == WM_RBUTTONUP { spot.alt.clone() } else { spot.act.clone() };
                            }
                        } else if hit.is_none() { act = Act::Close; }
                    }
                    WM_MOUSEWHEEL => if let Some((s, _)) = hover {
                        let by = -((msg.wParam.0 >> 16) as i16 as f32) / 2.0;
                        view.with(&st, motion, s, |cx, v| v.page.scroll(cx, &v.what, by)).transpose()?;
                    },
                    WM_TIMER if msg.wParam.0 == 1 => {
                        if bench {
                            const SEQ: [usize; 12] = [54, 55, 56, 57, 27, 49, 27, 50, 27, 51, 52, 27];
                            if samples.len() == SEQ.len() * 8 { break; }
                            act = key(SEQ[samples.len() % SEQ.len()]);
                            sample = true;
                        } else if beat.elapsed() >= Duration::from_millis(900) {
                            beat = Instant::now();
                            if carousel && st.retain_windows(|h| smooth_platform::wins::exists(*h)) {
                                dirty |= views::topic::VIEW;
                            }
                            let now = util::local_now();
                            if st.now / 60 != now / 60 { dirty |= views::topic::CLOCK; }
                            st.now = now;
                            if st.timer.is_some() { dirty |= views::topic::TIMER; }
                            if st.timer.as_ref().is_some_and(|t| t.left().is_zero()) { st.timer = None; }
                            if st.top_card.is_some() { dirty |= views::topic::TOP; }
                        }
                    }
                    _ => {}
                }
            }
            let t = Instant::now();
            if crate::dot::changed() { dirty |= views::topic::TOP; }
            if dot && matches!(act, Act::Dot) && crate::dot::active() {
                crate::dot::close();
                act = Act::None;
            } else if dot && matches!(act, Act::Dot) {
                let mut pt = POINT::default();
                if windows::Win32::Graphics::Gdi::ClientToScreen(h, &mut pt).as_bool() {
                    crate::dot::open(&Monitor { x: pt.x, y: pt.y, ..monitor.clone() }, view.scale, crate::layout::MARGIN, util::id(h));
                    act = Act::Close;
                }
            }
            let setting = matches!(act, Act::Set(_));
            dirty |= action(&mut st, &mut shown, act);
            if setting {
                motion = crate::app::App::appearance(&mut st);
                view.scale = monitor.scale * st.cfg.general.size.factor();
                view.ctx.w = monitor.w as f32 / view.scale;
                view.ctx.h = monitor.h as f32 / view.scale;
                view.restyle(&st, motion, true, None)?;
                if st.cfg.general.top_monitor == "off" {
                    st.top_card = None;
                    status = None;
                    if live { st.codex = None; }
                } else if live && status.is_none() {
                    status = crate::codex::watch(link.post(crate::jobs::Msg::Codex));
                }
            }
            if dirty != 0 {
                view.top_here = st.cfg.general.top_monitor != "off";
                view.refresh(&st, motion, &shown, dirty)?;
                load(&st);
            }
            view.tick(Instant::now());
            if sample { samples.push(t.elapsed().as_micros()); }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if bench {
            let json = serde_json::json!({"ready_us": ready, "samples_us": samples, "width": r.right, "height": r.bottom, "scale": scale, "reduced": motion.reduced});
            use std::io::Write;
            std::fs::File::create_new("preview-timing.json").and_then(|mut f| f.write_all(json.to_string().as_bytes())).map_err(|_| Error::from(E_FAIL))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn badge_preview_dismisses_one_then_only_the_remaining_group() {
        let mut st = preview_state(false);
        let mut shown = Shown::default();
        let other = st.notes.clone();
        let panel = render::pick(&mut st, "app-notes").unwrap().remove(0);
        let What::AppNotes(id) = panel.clone() else { panic!() };
        action(&mut st, &mut shown, Act::Toggle(panel));
        action(&mut st, &mut shown, Act::NoteDismiss(11));
        assert_eq!(st.badges[&id], [10, 12]);
        assert!(shown.panel.is_some());
        let batch = st.badges[&id].clone();
        action(&mut st, &mut shown, Act::AppNotesClear(batch));
        assert!(shown.panel.is_none());
        assert_eq!(st.notes, other);
    }

    #[test]
    fn preview_actions_cannot_reach_the_system() {
        let mut st = preview_state(false);
        let mut shown = Shown::default();
        for a in [Act::Quit, Act::Transfer(crate::transfer::Action::Import), Act::Tool(crate::tools::TASKS), Act::Window(1), Act::Launch(String::new()), Act::Admin(String::new())] {
            assert_eq!(action(&mut st, &mut shown, a), 0);
        }
        for k in 49..=53 {
            action(&mut st, &mut shown, key(k));
            assert!(shown.panel.is_some());
        }
        action(&mut st, &mut shown, key(55));
        assert_eq!(st.top_card, Some(Card::Media));
        assert!(shown.panel.is_none());
        action(&mut st, &mut shown, key(27));
        assert!(st.top_card.is_none());
        st.cfg.general.top_monitor = "off".into();
        assert_eq!(action(&mut st, &mut shown, key(54)), 0);
        assert!(st.top_card.is_none());
        assert!(st.cfg.bar.order.contains(&smooth_core::config::Island::Apps));
    }
}
