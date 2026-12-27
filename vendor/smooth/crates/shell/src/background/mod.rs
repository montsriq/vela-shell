//! Настройки рабочего стола. Профиль Frame Rust всегда остаётся у самого Frame.
use crate::app::App;
use crate::jobs::Msg;
use crate::state::{Page, What};
use crate::views::topic;
use smooth_core::i18n::tr;
use smooth_platform::{image, util, wallpaper, wins};
use std::path::Path;
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::{Common::COMDLG_FILTERSPEC, DSS_SLIDESHOW, DWPOS_SPAN};
use windows::Win32::UI::WindowsAndMessaging::*;

#[cfg(test)]
mod tests;

#[derive(Clone, PartialEq, Debug)]
pub struct Display {
    id: String,
    pub name: String,
    pub file: String,
}

#[derive(Default)]
pub struct Panel {
    pub displays: Vec<Display>,
    pub index: usize,
    pub preview: Option<String>,
    pub grass: Option<String>,
    pub controls: bool,
    pub busy: bool,
    undo: Option<(Display, String)>,
}

impl Panel {
    pub fn current(&self) -> Option<&Display> { self.displays.get(self.index) }

    fn select(&mut self, i: usize) {
        if i != self.index && i < self.displays.len() {
            self.index = i;
            self.preview = None;
        }
    }

    pub fn previous(&self) -> Option<&str> {
        let (after, before) = self.undo.as_ref()?;
        (self.current()? == after).then_some(before)
    }

    pub fn load(&mut self) {
        let id = self.current().map(|d| d.id.clone());
        self.displays = displays().unwrap_or_default();
        self.index = self.displays.iter().position(|d| Some(&d.id) == id.as_ref()).unwrap_or_default();
        self.preview = None;
        self.grass = std::env::current_exe().ok().and_then(|exe| {
            let folder = exe.parent()?.join(r"Wallpapers\wavy_grass_clock_v2");
            folder.join("project.json").is_file().then(|| folder.to_string_lossy().into_owned())
        });
        self.controls = frame_window().is_some();
    }
}

#[derive(Clone, Copy)]
pub enum Command { Pause = 1, Sound = 2, Next = 3 }

#[derive(Clone)]
pub enum Action {
    Load, Select(usize), Preview(String), Browse, Apply, Undo, Frame(Command),
}

pub enum Result {
    Loaded(Panel), Selected(Option<String>), Changed(Display, String), Failed(&'static str),
}

fn same_frame(actual: &str, expected: &str) -> bool {
    !expected.is_empty() && actual.eq_ignore_ascii_case(expected)
}

// В Frame 3.3–3.4 окно команд пересоздаётся при переключении горячих клавиш.
// Не посылаем сочетания клавиш в активное приложение.
fn frame_window() -> Option<HWND> {
    let path = crate::tools::frame()?;
    for n in 1..=32 {
        let class = HSTRING::from(format!("FrameRustHotkeyWin_{n}"));
        let Ok(h) = (unsafe { FindWindowExW(Some(HWND_MESSAGE), None, &class, None) }) else { continue };
        if util::process_path(wins::pid(h)).is_some_and(|p| same_frame(&p, &path.to_string_lossy())) {
            return Some(h);
        }
    }
    None
}

fn displays() -> windows::core::Result<Vec<Display>> {
    let desktop = wallpaper::desktop()?;
    let mut list = Vec::new();
    unsafe {
        // У слайд-шоу и растянутого фона нет независимого снимка для отката.
        if desktop.GetStatus()?.0 & DSS_SLIDESHOW.0 != 0 || desktop.GetPosition()? == DWPOS_SPAN {
            return Ok(Vec::new());
        }
        let monitors = util::monitors();
        for i in 0..desktop.GetMonitorDevicePathCount()? {
            let id = util::take(desktop.GetMonitorDevicePathAt(i)?);
            if id.is_empty() { continue; }
            let key = HSTRING::from(&id);
            let Ok(r) = desktop.GetMonitorRECT(&key) else { continue };
            let Some(m) = monitors.iter().find(|m| (m.x, m.y) == (r.left, r.top)) else { continue };
            let file = util::take(desktop.GetWallpaper(&key)?);
            let number = m.name.trim_start_matches(r"\\.\DISPLAY");
            let name = if m.primary { tr("Primary").into() } else { format!("{} {number}", tr("Display")) };
            list.push((m.x, m.y, Display { id, name, file }));
        }
    }
    list.sort_by_key(|(x, y, _)| (*x, *y));
    Ok(list.into_iter().map(|(_, _, screen)| screen).collect())
}

fn unchanged(before: &Display, now: &[Display]) -> bool {
    now.contains(before)
}

fn apply(mut before: Display, file: String) -> Result {
    if !Path::new(&before.file).is_file() {
        return Result::Failed("The previous picture is unavailable. Use Windows settings.");
    }
    if image::load(&file, 280).is_err() {
        return Result::Failed("Cannot open this picture");
    }
    if !unchanged(&before, &displays().unwrap_or_default()) {
        return Result::Failed("Display or picture changed. Reopen Wallpaper.");
    }
    let id = HSTRING::from(&before.id);
    if unsafe { wallpaper::desktop().and_then(|d| d.SetWallpaper(&id, &HSTRING::from(&file))) }.is_err() {
        return Result::Failed("Could not change the background");
    }
    let old = std::mem::replace(&mut before.file, file);
    Result::Changed(before, old)
}

fn browse() -> Result {
    let title = HSTRING::from(tr("Pictures"));
    let filter = COMDLG_FILTERSPEC { pszName: windows::core::PCWSTR(title.as_ptr()), pszSpec: w!("*.jpg;*.jpeg;*.png;*.bmp;*.webp") };
    match crate::transfer::choose(false, filter, w!("jpg")) {
        Ok(Some(path)) => {
            let path = path.to_string_lossy();
            if image::load(&path, 280).is_err() { return Result::Failed("Cannot open this picture"); }
            Result::Selected(Some(path.into_owned()))
        }
        Ok(None) => Result::Selected(None),
        Err(_) => Result::Failed("Could not open the file dialog"),
    }
}

impl App {
    pub fn background(&mut self, action: Action) {
        let panel = &mut self.st.background;
        if panel.busy { return; }
        self.dirty |= topic::VIEW;
        let work: Box<dyn FnOnce() -> Result + Send> = match action {
            Action::Select(i) => return panel.select(i),
            Action::Preview(p) => { panel.preview = Some(p); return; }
            Action::Frame(command) => {
                let sent = frame_window().is_some_and(|h| unsafe {
                    PostMessageW(Some(h), WM_HOTKEY, WPARAM(command as usize), LPARAM(0)).is_ok()
                });
                if !sent {
                    panel.controls = false;
                    self.say(tr("Wallpaper"), tr("Open Frame Rust and enable global shortcuts"));
                }
                return;
            }
            Action::Browse => Box::new(browse),
            Action::Load => {
                let mut next = Panel { displays: panel.displays.clone(), index: panel.index, ..Default::default() };
                Box::new(move || { next.load(); Result::Loaded(next) })
            }
            Action::Apply | Action::Undo => {
                let Some(before) = panel.current().cloned() else { return };
                let Some(path) = (if matches!(action, Action::Apply) { panel.preview.clone() } else { panel.previous().map(String::from) }) else { return };
                if path == before.file { return; }
                Box::new(move || apply(before, path))
            }
        };
        panel.busy = true;
        let link = self.link.clone();
        let worker = std::thread::Builder::new().name("desktop background".into()).spawn(move || {
            let result = unsafe {
                if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() {
                    let result = work();
                    CoUninitialize();
                    result
                } else { Result::Failed("Could not change the background") }
            };
            link.send(Msg::Background(result));
        });
        if worker.is_err() { self.finish_background(Result::Failed("Could not change the background")); }
    }

    pub fn finish_background(&mut self, result: Result) {
        self.dirty |= topic::VIEW;
        let panel = &mut self.st.background;
        panel.busy = false;
        match result {
            Result::Loaded(mut loaded) => {
                loaded.undo = panel.undo.take();
                *panel = loaded;
            }
            Result::Selected(Some(path)) => {
                if self.panel().is_none() {
                    self.st.background.busy = true;
                    self.open(What::Settings(Page::Wallpaper), None, None);
                    self.st.background.busy = false;
                }
                self.st.background.preview = Some(path);
            }
            Result::Selected(None) => {}
            Result::Changed(after, old) => {
                panel.preview = None;
                panel.displays[panel.index] = after.clone();
                panel.undo = Some((after, old));
                self.wallpaper();
                self.say(tr("Wallpaper"), tr("Windows background changed"));
            }
            Result::Failed(error) => self.say(tr("Wallpaper"), tr(error)),
        }
    }
}
