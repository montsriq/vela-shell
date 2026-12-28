//! Диалоги и чтение внешнего файла работают вне потока панели.
use crate::app::App;
use crate::jobs::Msg;
use smooth_core::config::Config;
use smooth_core::i18n::tr;
use smooth_platform::util;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::{HSTRING, w};
use windows::Win32::Foundation::ERROR_CANCELLED;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
mod parts;
mod google;
pub mod sync;
pub use parts::Parts;

#[derive(Clone, Copy, PartialEq)]
pub enum Action { Export, Import, Restore }

pub enum Outcome {
    Cancelled,
    Failed(&'static str),
    Exported,
    Apply(Box<Config>, Box<Config>),
}

static BUSY: AtomicBool = AtomicBool::new(false);

pub fn backup_exists() -> bool {
    util::data_dir().join(file::BACKUP).is_file()
}

pub fn export_saved(path: &Path) -> io::Result<()> {
    let source = std::fs::read_to_string(util::data_dir().join("config.toml"))?;
    let cfg: Config = toml::from_str(&source).map_err(|_| io::ErrorKind::InvalidData)?;
    file::export(path, &cfg, false)
}

pub(crate) fn choose(save: bool, filter: COMDLG_FILTERSPEC, extension: windows::core::PCWSTR) -> windows::core::Result<Option<PathBuf>> {
    unsafe {
        let class = if save { FileSaveDialog } else { FileOpenDialog };
        let d: IFileDialog = CoCreateInstance(&class, None, CLSCTX_INPROC_SERVER)?;
        let flags = if save { FOS_OVERWRITEPROMPT } else { FOS_FILEMUSTEXIST };
        d.SetOptions(d.GetOptions()? | flags | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_DONTADDTORECENT)?;
        d.SetFileTypes(&[filter])?;
        d.SetDefaultExtension(extension)?;
        if save { d.SetFileName(w!("Vela Settings.vela"))?; }
        if let Err(e) = d.Show(None) {
            if e.code() == ERROR_CANCELLED.to_hresult() { return Ok(None); }
            return Err(e);
        }
        let name = util::take(d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?);
        Ok(Some(PathBuf::from(name)))
    }
}

fn run(action: Action, current: Config, parts: Parts) -> Outcome {
    let parts = if action == Action::Restore { Parts::default() } else { parts };
    if !parts.valid() { return Outcome::Failed("Select at least one group"); }
    let path = if action == Action::Restore {
        util::data_dir().join(file::BACKUP)
    } else {
        let filter = COMDLG_FILTERSPEC { pszName: w!("Vela Shell (*.vela)"), pszSpec: w!("*.vela") };
        match choose(action == Action::Export, filter, w!("vela")) {
            Ok(Some(p)) => p,
            Ok(None) => return Outcome::Cancelled,
            Err(_) => return Outcome::Failed("Could not open the file dialog"),
        }
    };
    if action == Action::Export {
        if path.file_name().is_some_and(|s| s.eq_ignore_ascii_case(file::BACKUP)) {
            return Outcome::Failed("Choose another file name");
        }
        return match file::export_parts(&path, &current, true, parts) {
            Ok(()) => Outcome::Exported,
            Err(_) => Outcome::Failed("Could not save the .vela file"),
        };
    }
    let (next, included) = match file::load_parts(&path, &current, parts) {
        Ok(v) => v,
        Err(e) if e.kind() == io::ErrorKind::NotFound && path.is_file() => return Outcome::Failed("None of the selected groups are in this file"),
        Err(_) => return Outcome::Failed("Cannot read this settings file. Nothing changed."),
    };
    let prompt = if action == Action::Restore {
        tr("Restore the previous settings? Your current settings will be backed up.")
    } else {
        tr("Apply settings from this file? Only import files you trust. Your current settings will be backed up.")
    };
    let groups = included.labels().map(tr).collect::<Vec<_>>().join(", ");
    let description = format!("{prompt}\n\n{groups}");
    let yes = unsafe {
        MessageBoxW(None, &HSTRING::from(description), w!("Vela Shell"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_SETFOREGROUND) == IDYES
    };
    if !yes { return Outcome::Cancelled; }
    Outcome::Apply(Box::new(current), Box::new(next))
}

impl App {
    pub fn transfer(&mut self, action: Action) {
        if BUSY.swap(true, Ordering::AcqRel) { return; }
        let link = self.link.clone();
        let cfg = self.st.cfg.clone();
        let parts = self.st.parts;
        let worker = std::thread::Builder::new().name("settings transfer".into()).spawn(move || {
            let result = unsafe {
                if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() {
                    let result = run(action, cfg, parts);
                    CoUninitialize();
                    result
                } else {
                    Outcome::Failed("Could not open the file dialog")
                }
            };
            link.send(Msg::Transfer(result));
        });
        if worker.is_err() { self.finish_transfer(Outcome::Failed("Could not open the file dialog")); }
    }

    pub fn finish_transfer(&mut self, result: Outcome) {
        BUSY.store(false, Ordering::Release);
        let text = match result {
            Outcome::Cancelled => return,
            Outcome::Exported => "Settings exported",
            Outcome::Failed(reason) => reason,
            Outcome::Apply(before, next) => {
                if *before != self.st.cfg {
                    "Settings changed while the dialog was open. Try again."
                } else if before == next {
                    "These settings are already in use"
                } else if file::commit(&util::data_dir(), &before, &next).is_err() {
                    "Could not save settings. Nothing changed."
                } else {
                    self.st.has_backup = true;
                    self.set(|c| *c = *next);
                    self.unsaved.config = false;
                    "Settings applied"
                }
            }
        };
        self.say(tr("Transfer settings"), tr(text));
    }
}
mod file;
