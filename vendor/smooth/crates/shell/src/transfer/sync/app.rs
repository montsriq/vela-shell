use super::*;
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::state::{Page, What};
use crate::views::topic;
use smooth_core::i18n::tr;

#[derive(Default)]
pub struct State {
    pub connected: bool,
    pub configured: bool,
    pub busy: bool,
    pub conflict: Option<Pair>,
    pub(super) error: Option<Error>,
    synced: bool,
    disconnect_failed: bool,
}

impl State {
    pub fn example_conflict() -> Self {
        let pair = Pair { local: [1; 32], remote: [2; 32] };
        Self { configured: true, connected: true, conflict: Some(pair), ..Self::default() }
    }

    pub fn load() -> Self {
        Self { configured: google::configured(), connected: google::connected(), ..Self::default() }
    }

    pub fn needs_login(&self) -> bool {
        !self.connected || self.disconnect_failed || self.error == Some(Error::Auth)
    }

    pub fn can_check(&self) -> bool {
        !self.needs_login() && !self.busy && self.conflict.is_none()
    }

    pub fn message(&self) -> &'static str {
        if self.busy { return tr("Sync in progress"); }
        if self.disconnect_failed { return tr("Could not sign out. Sync paused for this session."); }
        if self.conflict.is_some() { return tr("Settings differ. Choose which copy to keep."); }
        match self.error {
            Some(Error::Auth) => tr("Sign in again to continue syncing"),
            Some(Error::Unconfigured) => tr("Check the Google desktop client file"),
            Some(Error::Network) => tr("Google Drive is unavailable. Vela will retry."),
            Some(Error::Storage) => tr("Cannot read or save local settings"),
            Some(Error::Resave) => tr("Change a setting to save it in this version of Vela"),
            Some(Error::Invalid) => tr("Invalid settings or Google Drive response"),
            Some(Error::Conflict) => tr("Settings changed during sync. Try again."),
            Some(Error::Cancelled) => tr("Sign-in cancelled"),
            None if self.synced => tr("Settings are up to date"),
            None if self.connected => tr("Automatic sync is on"),
            None => tr("Sign in to sync settings across your PCs"),
        }
    }
}

impl App {
    pub fn cloud(&mut self, action: Action) {
        if self.run.trial || self.run.hands_off || self.st.cloud.busy { return; }
        if action == Action::Check && !self.st.cloud.can_check() { return; }
        if action == Action::Connect && !self.st.cloud.connected && google::configured()
            && matches!(util::data_dir().join("config.toml").try_exists(), Ok(false)) {
            self.unsaved.config = true;
            self.save();
        }
        let seen = self.st.cloud.conflict;
        if matches!(action, Action::UsePc | Action::UseDrive) && seen.is_none() { return; }
        self.st.cloud.busy = true;
        self.dirty |= topic::VIEW;
        let cfg = self.st.cfg.clone();
        let link = self.link.clone();
        let worker = std::thread::Builder::new().name("settings sync".into()).spawn(move || {
            let result = run(action, cfg, seen);
            link.send(Msg::Cloud(action, result));
        });
        if worker.is_err() { self.finish_cloud(action, Err(Error::Storage)); }
    }

    fn apply_cloud(&mut self, expected: Stamp, digest: Stamp, bytes: &[u8]) -> Result<(), Error> {
        // Пока работал запрос, могли измениться и локальные непереносимые поля.
        let (next, service) = unpack(bytes, &self.st.cfg).map_err(|_| Error::Invalid)?;
        apply(&util::data_dir(), &self.st.cfg, expected, &next, service)?;
        if next != self.st.cfg {
            self.st.has_backup = true;
            self.set(|c| *c = next);
            self.unsaved.config = false;
        }
        remember(digest)
    }

    pub fn finish_cloud(&mut self, action: Action, result: Outcome) {
        let mut state = State::load();
        match result {
            Ok(Change::Disconnected) => {}
            Ok(Change::Synced) => state.synced = true,
            Ok(Change::Conflict(pair)) => state.conflict = Some(pair),
            Ok(Change::Download(expected, digest, bytes)) => {
                state.error = self.apply_cloud(expected, digest, &bytes).err();
                state.synced = state.error.is_none();
            }
            Err(error) => {
                state.error = Some(error);
                state.disconnect_failed = action == Action::Disconnect;
            }
        }
        if state.can_check() { self.after(Tick::Cloud, 3 * 60_000); }
        self.st.cloud = state;
        self.dirty |= topic::VIEW;
        if action == Action::Connect {
            self.open(What::Settings(Page::Transfer), None, None);
        } else if action == Action::Check && self.st.cloud.conflict.is_some() {
            self.say(tr("Transfer settings"), tr("Settings differ. Choose which copy to keep."));
        }
    }
}
