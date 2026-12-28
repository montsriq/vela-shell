//! Маршруты запуска из оболочки. Системные назначения не меняем.
pub mod index;

use crate::ui::g;
use smooth_core::config::{FileManager, Tools};
use smooth_core::i18n::tr;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use winrust_common::launch;

pub type Provider = FileManager;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tool {
    pub key: &'static str,
    pub en: &'static str,
    pub ru: &'static str,
    pub glyph: char,
    exe: &'static str,
    arg: &'static str,
}

const fn tool(key: &'static str, en: &'static str, ru: &'static str, glyph: char, exe: &'static str) -> Tool {
    if exe.is_empty() {
        Tool { key, en, ru, glyph, exe: "wintools.exe", arg: key }
    } else {
        Tool { key, en, ru, glyph, exe, arg: "" }
    }
}

pub const FILES: Tool = tool("files", "File Explorer", "Проводник", g::FOLDER, "rust-explorer.exe");
pub const TASKS: Tool = tool("tasks", "Task Manager", "Диспетчер задач", g::SPEED, "Task manager.exe");
pub const SETTINGS: Tool = tool("settings", "System settings", "Параметры системы", g::SETTINGS, "rust-settings.exe");
pub const CINEMA: Tool = tool("cinema", "Cinema", "Кино", g::MOVIES, "vela-cinema.exe");
pub const ALL: &[Tool] = &[
    FILES,
    TASKS,
    SETTINGS,
    tool("photos", "Photo viewer", "Просмотр фотографий", g::PICTURE, "photoview.exe"),
    tool("notepad", "Notepad", "Блокнот", g::TEXT, ""),
    tool("calc", "Calculator", "Калькулятор", g::CALC, ""),
    tool("player", "Media player", "Медиаплеер", g::PLAY, ""),
    CINEMA,
    tool("events", "Event Viewer", "Просмотр событий", g::FILE, ""),
    tool("devices", "Device Manager", "Диспетчер устройств", g::SCREEN, ""),
    tool("disks", "Disk Management", "Управление дисками", g::DISK, ""),
    tool("regedit", "Registry Editor", "Редактор реестра", g::CODE, ""),
];

#[derive(Default, PartialEq, Eq)]
pub struct Inventory {
    pub ready: bool,
    pub available: BTreeSet<&'static str>,
    pub arke: bool,
    pub frame: bool,
}

pub fn arke() -> PathBuf {
    Path::new(&launch::program_files_dir()).join(r"Arke\arke.exe")
}

fn tools_dir() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("tools"))
}

pub fn frame() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Programs\frame-rust\frame-rust.exe"))
}

/// Вызывается вместе со сканированием приложений, вне потока отрисовки.
pub fn scan() -> Inventory {
    let dir = tools_dir();
    let available = ALL.iter().filter(|t| dir.as_ref().is_some_and(|p| p.join(t.exe).is_file())).map(|t| t.key).collect();
    let frame = frame().is_some_and(|p| p.is_file());
    Inventory { ready: true, available, arke: arke().is_file(), frame }
}

impl Tool {
    pub fn name(self) -> &'static str {
        tr(self.en)
    }

    fn provider(self, cfg: &Tools, present: bool) -> Option<Provider> {
        if self == FILES {
            return Some(if present { cfg.files } else { Provider::Windows });
        }
        if present && !cfg.disabled.contains(self.key) {
            Some(Provider::WinRust)
        } else if self == TASKS || self == SETTINGS {
            Some(Provider::Windows)
        } else {
            None
        }
    }

    pub fn route(self, cfg: &Tools, inventory: &Inventory) -> Option<Provider> {
        let arke = self == FILES && cfg.files == FileManager::Arke;
        self.provider(cfg, if arke { inventory.arke } else { inventory.available.contains(self.key) })
    }

    pub fn launch(self, provider: Provider, dark: bool) -> bool {
        use winrust_common::style::Style;
        match provider {
            Provider::Windows if self == SETTINGS => smooth_platform::util::open("ms-settings:"),
            Provider::Windows if self == TASKS => smooth_platform::util::open(&launch::system_program("taskmgr.exe")),
            Provider::Windows if self == FILES => smooth_platform::util::open(&launch::system_program("explorer.exe")),
            Provider::Arke if self == FILES => launch::executable_args(&arke(), &[]),
            Provider::WinRust => tools_dir().is_some_and(|dir| {
                let path = dir.join(self.exe);
                let args = [self.arg];
                let style = if dark { Style::Win11Dark } else { Style::Win11Light };
                launch::executable_with_style(&path, if self.arg.is_empty() { &[] } else { &args }, Some(style))
            }),
            _ => false,
        }
    }
}

pub fn label(provider: Provider) -> &'static str {
    match provider {
        Provider::WinRust => "WinRust",
        Provider::Windows => "Windows",
        Provider::Arke => "Arke",
    }
}

pub fn file_manager_name(cfg: &Tools, inventory: &Inventory) -> &'static str {
    match FILES.route(cfg, inventory) {
        Some(Provider::Arke) => "Arke",
        _ => FILES.name(),
    }
}

pub fn cinema_slot(st: &crate::state::State, tasks: &[smooth_core::tasks::Task]) -> Option<Tool> {
    let tool = st.cinema()?;
    let matches = |path: &str| path.rsplit(['\\', '/']).next().is_some_and(|name| name.eq_ignore_ascii_case(tool.exe));
    // У ярлыка вместо пути может быть собственный идентификатор.
    let on_bar = tasks.iter().any(|t| matches(&t.id))
        || st.wins.iter().any(|w| matches(&w.exe) && tasks.iter().any(|t| t.windows.contains(&w.hwnd)));
    (!on_bar).then_some(tool)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arke_label_follows_the_available_provider() {
        let cfg = Tools { files: Provider::Arke, ..Default::default() };
        let inventory = Inventory { arke: true, ..Default::default() };
        assert_eq!(FILES.route(&cfg, &inventory), Some(Provider::Arke));
        assert_eq!(file_manager_name(&cfg, &inventory), "Arke");
        assert_eq!(file_manager_name(&cfg, &Inventory::default()), FILES.name());
    }

    #[test]
    fn one_file_manager_at_a_time_and_windows_when_missing() {
        let mut cfg = Tools::default();
        assert_eq!(FILES.provider(&cfg, true), Some(Provider::WinRust));
        cfg.files = FileManager::Arke;
        assert_eq!(FILES.provider(&cfg, true), Some(Provider::Arke));
        assert_eq!(FILES.provider(&cfg, false), Some(Provider::Windows));
        cfg.files = FileManager::Windows;
        assert_eq!(FILES.provider(&cfg, true), Some(Provider::Windows));
    }

    #[test]
    fn preferences_only_disable_their_own_route() {
        let mut cfg = Tools::default();
        cfg.disabled.insert(TASKS.key.into());
        assert_eq!(TASKS.provider(&cfg, true), Some(Provider::Windows));
        assert_eq!(SETTINGS.provider(&cfg, true), Some(Provider::WinRust));
        assert_eq!(SETTINGS.provider(&cfg, false), Some(Provider::Windows));
        let calc = ALL.iter().find(|t| t.key == "calc").unwrap();
        assert_eq!(calc.provider(&cfg, false), None);
        assert_eq!(calc.provider(&cfg, true), Some(Provider::WinRust));
        cfg.disabled.insert(calc.key.into());
        assert_eq!(calc.provider(&cfg, true), None);
    }

    #[test]
    fn tools_use_a_fixed_leaf_name_and_never_start_another_shell() {
        let mut keys = std::collections::BTreeSet::new();
        for tool in ALL {
            assert!(keys.insert(tool.key));
            assert!(smooth_core::i18n::known(tool.en));
            assert_eq!(Path::new(tool.exe).file_name().unwrap(), tool.exe);
            assert!(!matches!(tool.exe, "rs.exe" | "rs-launcher.exe" | "topbar.exe" | "rs-shell.exe" | "reshell.exe"));
            assert_ne!(tool.arg, "--desktop");
        }
    }
}
