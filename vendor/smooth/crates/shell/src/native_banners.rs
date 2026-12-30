//! Только визуальные баннеры разрешённых приложений. Звук и центр уведомлений не меняем.
use smooth_platform::util;
use std::collections::BTreeMap;
use windows::Win32::System::Registry::HKEY_CURRENT_USER as USER;

const ROOT: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const VALUE: &str = "ShowBanner";
type Journal = BTreeMap<String, Option<u32>>;

// У ChatGPT и вспомогательных процессов Codex один пакет, но разные идентификаторы.
pub const CHATGPT: &str = "OpenAI.Codex_2p2nqsd0c76g0!App";

pub fn has_chatgpt(ids: &[String]) -> bool {
    ids.iter().any(|id| id == CHATGPT)
}

pub fn toggle_chatgpt(ids: &mut Vec<String>) {
    if has_chatgpt(ids) { ids.retain(|id| id != CHATGPT); } else { ids.push(CHATGPT.into()); }
}

pub fn visible(app: &str, id: &str, managed: &[String]) -> bool {
    if id == CHATGPT { return has_chatgpt(managed); }
    ![app, id].iter().any(|s| s.to_ascii_lowercase().contains("codex"))
}

fn ordinary(id: &str) -> bool {
    if id == CHATGPT { return true; }
    let id = id.to_ascii_lowercase();
    !id.is_empty() && id.len() <= 255 && !id.contains(['\\', '/', '\0']) && !id.starts_with(['{', '.'])
        && !["windows", "microsoft.windows", "microsoftwindows.", "ms-settings"].iter().any(|s| id.starts_with(s))
        && !["systemtoast", "security", "sechealth", "defender", "antivirus", "kaspersky",
             "avast", "eset.", "bitdefender", "anyconnect", "vpn", "codex", "notifyicongeneratedaumid_"]
            .iter().any(|s| id.contains(s))
}

fn restore_needed(previous: Option<u32>, current: Option<u32>) -> bool {
    matches!(previous, None | Some(1)) && current == Some(0)
}

/// Сначала записываем исходные значения. При сбое восстановление повторит сторожевой процесс.
pub fn sync(allowed: &[String]) -> Vec<String> {
    let file = util::data_dir().join("original-banners.json");
    let mut saved: Journal = match std::fs::read(&file) {
        Ok(data) => match serde_json::from_slice(&data) { Ok(v) => v, Err(_) => return vec![] },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Journal::new(),
        Err(_) => return vec![],
    };
    if saved.is_empty() && allowed.is_empty() { return vec![]; }
    let registered = util::reg_keys(USER, ROOT);
    if registered.is_empty() { return vec![]; }
    let before = saved.clone();
    let mut active = Vec::new();
    saved.retain(|id, &mut previous| {
        if !ordinary(id) || !registered.contains(id) { return false; }
        let path = format!(r"{ROOT}\{id}");
        if !restore_needed(previous, util::reg_u32(USER, &path, VALUE)) { return false; }
        if allowed.contains(id) {
            active.push(id.clone());
            return true;
        }
        if let Some(value) = previous {
            return util::reg_set_u32(USER, &path, VALUE, value).is_err();
        }
        util::reg_delete(USER, &path, VALUE);
        util::reg_u32(USER, &path, VALUE) == Some(0)
    });
    for id in allowed {
        if !ordinary(id) || !registered.contains(id) || before.contains_key(id) { continue; }
        let path = format!(r"{ROOT}\{id}");
        let old = util::reg_u32(USER, &path, VALUE);
        if old.is_some_and(|v| v != 1) || old.is_none() && util::reg_bytes(USER, &path, VALUE).is_some()
            || util::reg_u32(USER, &path, "Enabled") == Some(0) || util::reg_u32(USER, &path, "ShowInActionCenter") == Some(0) {
            continue;
        }
        saved.insert(id.clone(), old);
    }
    if before == saved || smooth_core::store::save(&file, &saved).is_err() { return active; }
    for id in saved.keys().filter(|id| !before.contains_key(*id)) {
        let path = format!(r"{ROOT}\{id}");
        if util::reg_set_u32(USER, &path, VALUE, 0).is_ok() { active.push(id.clone()); }
    }
    active
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected_and_invalid_names_never_become_registry_paths() {
        for id in ["", "Microsoft.Windows.ShellExperienceHost", "Windows.SystemToast.SecurityAndMaintenance",
            "Microsoft.SecHealthUI_xyz!App", "Kaspersky", "Cisco.AnyConnect", "org.openvpn.client", "App\\Other", "App\0tail", "OpenAI.Codex"] {
            assert!(!ordinary(id), "{id}");
        }
        assert!(ordinary("OpenAI.Codex_2p2nqsd0c76g0!App"));
        assert!(!ordinary("OpenAI.Codex_2p2nqsd0c76g0!CodexCoreCommandRunner"));
        assert!(!ordinary("OpenAI.Codex_2p2nqsd0c76g0!App.other"));
        assert!(ordinary("Telegram.TelegramDesktop"));
        assert!(ordinary("Microsoft.VisualStudioCode"));
        assert!(ordinary("Docker.DockerForWindows.Settings"));
        assert!(!ordinary("MicrosoftWindows.CrossDevice!SettingsUXHostApp"));
    }

    #[test]
    fn chatgpt_requires_managed_banners_and_never_admits_other_codex_sources() {
        let mut ids = vec!["Chrome".to_owned()];
        assert!(!visible("ChatGPT", CHATGPT, &ids));
        toggle_chatgpt(&mut ids);
        assert!(visible("ChatGPT", CHATGPT, &ids));
        assert!(!visible("ChatGPT", "OpenAI.Codex", &ids));
        assert!(!visible("Codex", "other", &ids));
        toggle_chatgpt(&mut ids);
        assert_eq!(ids, ["Chrome"]);
        assert!(visible("Chrome", "Chrome", &ids));
        assert!(!visible("ChatGPT", CHATGPT, &ids));
    }

    #[test]
    fn only_our_zero_restores_the_original_value() {
        assert!(restore_needed(None, Some(0)));
        assert!(restore_needed(Some(1), Some(0)));
        assert!(!restore_needed(Some(0), Some(0)));
        assert!(!restore_needed(None, Some(1)));
        assert!(!restore_needed(Some(1), None));
    }
}
