//! Раскладку определяет окно ввода. При открытии меню запоминаем, кому вернуть фокус.
use crate::app::{App, Tick};
use crate::overlay::Panel;
use crate::state::What;
use crate::views::{island::Brief, topic};
use smooth_core::{i18n::tr, rect};
use smooth_platform::{util, wins};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Globalization::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn locale(id: isize, kind: u32) -> String {
    let mut buf = [0; 128];
    let n = unsafe { GetLocaleInfoW(id as u32 & 0xffff, kind, Some(&mut buf)) }.max(1) as usize;
    String::from_utf16_lossy(&buf[..n - 1])
}

fn tag(id: isize) -> String {
    let code = locale(id, LOCALE_SISO639LANGNAME);
    if code.is_empty() { "??".into() } else { code.to_ascii_uppercase() }
}

fn installed() -> Vec<isize> {
    unsafe {
        let mut list = vec![HKL::default(); GetKeyboardLayoutList(None).max(0) as usize];
        if list.is_empty() { return vec![]; }
        let n = GetKeyboardLayoutList(Some(&mut list)).max(0) as usize;
        list.into_iter().take(n).map(|h| h.0 as isize).collect()
    }
}

pub fn choices() -> Vec<(isize, String)> {
    let ids = installed();
    ids.iter().map(|&id| {
        let mut name = format!("{} · {}", tag(id), locale(id, LOCALE_SLOCALIZEDDISPLAYNAME));
        if ids.iter().any(|&other| other != id && other as u16 == id as u16) {
            name.push_str(&format!(" ({:04X})", (id as u32) >> 16));
        }
        (id, name)
    }).collect()
}

fn focus(window: isize) -> isize {
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe {
        let tid = GetWindowThreadProcessId(util::hwnd(window), None);
        if tid != 0 && GetGUIThreadInfo(tid, &mut info).is_ok() && !info.hwndFocus.is_invalid() {
            return util::id(info.hwndFocus);
        }
    }
    window
}

fn current(window: isize) -> isize {
    unsafe {
        let tid = GetWindowThreadProcessId(util::hwnd(focus(window)), None);
        if tid == 0 { 0 } else { GetKeyboardLayout(tid).0 as isize }
    }
}

fn request(window: isize, id: isize) -> bool {
    if !wins::exists(window) || !installed().contains(&id) { return false; }
    unsafe { PostMessageW(Some(util::hwnd(focus(window))), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(id)).is_ok() }
}

fn input_window(front: isize, shell: bool, editing: bool, previous: isize) -> isize {
    if shell && !editing && previous != 0 { previous } else { front }
}

impl App {
    pub fn layout_window(&self) -> isize {
        let front = wins::foreground();
        let shell = self.screens.iter().any(|s| s.input == front);
        let window = input_window(front, shell, self.st.field.is_some(), self.before());
        if window != front && !wins::exists(window) { front } else { window }
    }

    pub fn choose_layout(&mut self, target: isize, id: isize) {
        if self.run.hands_off || self.run.trial { return; }
        let front = wins::foreground();
        if front != target && self.screens.iter().any(|s| s.input == front) && wins::exists(target) {
            wins::activate(target);
        }
        if target == 0 || wins::foreground() != target || !request(target, id) {
            self.say(tr("Keyboard layout"), tr("Could not switch layout"));
        }
        self.after(Tick::Layout, 40);
    }

    pub fn read_layout(&mut self) {
        let g = &self.st.cfg.general;
        if !g.layout_bar && !g.layout_cursor && (!g.layout_island || g.top_monitor == "off") {
            self.st.layout_id = 0;
            self.st.layout_tag.clear();
            return;
        }
        if self.game || self.run.hands_off { return; }
        self.after(Tick::Layout, 200);
        let front = self.layout_window();
        if front == 0 { return; }
        let id = current(front);
        if id == 0 || id == self.st.layout_id { return; }
        let initial = self.st.layout_id == 0;
        self.st.layout_id = id;
        self.st.layout_tag = tag(id);
        if self.st.cfg.general.layout_bar { self.dirty |= topic::LAYOUT; }
        if initial { return; }
        if self.st.brief.is_none() || self.st.brief == Some(Brief::Layout) {
            self.brief(Brief::Layout);
        }
        if !self.st.cfg.general.layout_cursor || self.shown.picker.is_some() { return; }
        let (x, y) = self.pointer();
        let monitor = util::monitor_at(x, y);
        if self.covered.contains(&monitor) { return; }
        let Some(s) = self.screen(monitor) else { return };
        let (x, y) = s.point(x - s.m.x, y - s.m.y);
        let dx = if x + 84.0 > s.ctx.w { -46.0 } else { 46.0 };
        self.shown.layout_tip = Some(Panel { what: What::Tip(self.st.layout_tag.clone()), monitor, from: rect(x + dx, y, 0.0, 0.0) });
        self.later(Tick::LayoutTip, 900);
        self.dirty |= topic::VIEW;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_keep_previous_window_but_search_uses_its_own_layout() {
        assert_eq!(input_window(7, false, false, 5), 7);
        assert_eq!(input_window(7, true, false, 5), 5);
        assert_eq!(input_window(7, true, true, 5), 7);
        assert_eq!(input_window(7, true, false, 0), 7);
    }

    #[test]
    fn installed_layouts_are_selectable_and_unknown_requests_are_rejected() {
        let list = choices();
        assert!(!list.is_empty());
        assert!(list.iter().all(|(id, name)| *id != 0 && name.starts_with(&tag(*id))));
        assert!(!request(0, list[0].0));
        assert!(!request(wins::foreground(), 0));
    }

    #[test]
    fn layout_tag_comes_from_the_language_not_the_keyboard_variant() {
        assert_eq!(tag(0x0409), "EN");
        assert_eq!(tag(0x0419), "RU");
        assert_eq!(tag(0x0001_0409), "EN");
        assert_eq!(tag(0x0415), "PL");
    }
}
