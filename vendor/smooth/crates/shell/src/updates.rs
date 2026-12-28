//! Проверяем подписанную версию и хеш до запуска установщика. Источник обновлений фиксирован.
use crate::state::{State, To, Toast};
use smooth_core::config::Destination;
use smooth_core::i18n::tr;
use smooth_core::release::{self, Note, Release, Version, FILE, REPO};
use smooth_platform::{util, web};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::process::Command;
use std::time::{Duration, Instant};

#[allow(dead_code)]
#[path = "../../../../../src/update/manifest.rs"]
mod manifest;

const KEY: &str = include_str!("../../../../../packaging/vela.pub");
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn signed_release(r: &release::Release, data: &[u8], signature: &str, key: &str) -> bool {
    manifest::verify(data, signature, key).is_ok_and(|m| {
        m.version == format!("v{}", r.version) && m.files == [(r.sum.clone(), FILE.to_owned())]
    })
}

pub fn check(verify_only: bool) -> Result<()> {
    let json = web::get(&format!("https://api.github.com/repos/{REPO}/releases/latest"))?;
    let r = release::read(&json).ok_or("Invalid stable release")?;
    if !verify_only && r.version <= Version::own() { return Ok(()); }
    let base = format!("https://github.com/{REPO}/releases/download/v{}", r.version);
    let text = web::fetch(&format!("{base}/manifest.txt"), 4096, |_| {})?;
    let sig = web::fetch(&format!("{base}/manifest.sig"), 256, |_| {})?;
    if !signed_release(&r, &text, std::str::from_utf8(&sig)?, KEY) { return Err("Invalid signature or tag".into()); }
    let exe = web::fetch(&r.url, r.size as usize, |_| {})?;
    if exe.len() as u64 != r.size || manifest::sha256_hex(&exe) != r.sum { return Err("Invalid download".into()); }
    if verify_only { return Ok(()); }
    let dir = util::data_dir().join("updates");
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("VelaShell-{}-{}.exe", r.version, util::now()));
    OpenOptions::new().create_new(true).write(true).open(&path)?.write_all(&exe)?;
    drop(exe);
    // Удерживаем файл без доступа на запись и удаление от повторной проверки до запуска.
    let mut lock = OpenOptions::new().read(true).share_mode(1).open(&path)?;
    let mut bytes = vec![];
    Read::by_ref(&mut lock).take(r.size + 1).read_to_end(&mut bytes)?;
    if manifest::sha256_hex(&bytes) != r.sum { return Err("Installer changed".into()); }
    if !smooth_core::config::Config::load(&util::data_dir().join("config.toml")).general.updates { return Ok(()); }
    Command::new(&path).current_dir(&dir)
        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/VELAUPDATE=1"]).spawn()?;
    Ok(())
}

pub fn after_install(arg: &str) -> bool {
    arg == format!("--updated={}", Version::own())
}

// Краткий список входит в подписанную сборку и не зависит от следующего релиза на GitHub.
pub fn installed() -> Release {
    let version = Version::own();
    Release {
        version,
        notes: vec![
            Note::Item(tr("Open Cinema from the taskbar or Start. It remembers your last service.").into()),
            Note::Item(tr("Sync settings via Google Drive with your own OAuth client.").into()),
            Note::Item(tr("Task Scheduler starts Vela at sign-in without a delay. Updates keep this setting.").into()),
            Note::Item(tr("Choose Roomy for disk cleanup or Geek Uninstaller to remove apps during manual setup.").into()),
            Note::Item(tr("Automatic updates skip optional apps and show a notification with the highlights.").into()),
            Note::Item(tr("Reopen these notes any time in Settings → About.").into()),
        ],
        page: format!("https://github.com/{REPO}/releases/tag/v{version}"),
        url: String::new(), api: String::new(), size: 0, sum: String::new(),
    }
}

pub fn notice(seconds: u32) -> Toast {
    let note = smooth_platform::notify::Note {
        id: 0, app: smooth_core::APP.into(), aumid: String::new(),
        title: tr("Vela Shell {} installed").replace("{}", &Version::own().to_string()),
        body: tr("Cinema, sync and faster sign-in").into(),
        at: util::now(), face: None, link: None,
    };
    Toast { note, until: Instant::now() + Duration::from_secs(seconds as u64), to: To::Update }
}

pub fn present(st: &mut State, toast: Toast, island_visible: bool) {
    let dest = st.cfg.alerts.destination();
    if dest == Destination::Corner || dest == Destination::Island && island_visible {
        st.banners.push(std::rc::Rc::new(toast));
    } else {
        // Собственные сообщения Vela доступны и без доступа к уведомлениям Windows.
        st.toast = Some(toast);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn notice_requires_the_installers_restart_for_this_version() {
        assert!(after_install(&format!("--updated={}", Version::own())));
        for arg in ["", "--updated", "--updated=0.0.0", "--updated=latest", "--check-update"] {
            assert!(!after_install(arg));
        }
    }

    #[test]
    fn notice_uses_one_surface_and_falls_back_when_the_island_is_hidden() {
        use smooth_core::config::Destination::*;
        let look = smooth_platform::util::SystemLook {
            dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None,
        };
        for (destination, island, banner) in [
            (Corner, false, true), (Island, true, true), (Island, false, false),
            (Pill, true, false), (Windows, true, false),
        ] {
            let mut st = State::new(Default::default(), look);
            st.cfg.alerts.placement = Some(destination);
            present(&mut st, notice(6), island);
            assert_eq!(st.banners.len(), usize::from(banner));
            assert_eq!(st.toast.is_none(), banner);
            assert!(st.notes.is_empty());
        }
    }

    #[test]
    fn installed_notes_match_the_notice_and_never_offer_an_install() {
        let toast = notice(8);
        assert_eq!(toast.to, crate::state::To::Update);
        let current = installed();
        assert_eq!(current.version, Version::own());
        assert_eq!(current.page, format!("https://github.com/{REPO}/releases/tag/v{}", Version::own()));
        assert!(toast.note.title.contains(&current.version.to_string()));
        assert!(!toast.note.body.is_empty());
        assert!(current.notes.len() >= 2);
        let state = crate::state::Update { release: Some(current), ..Default::default() };
        assert!(state.newer().is_none() && !state.busy());
    }

    #[test]
    fn signature_binds_name_hash_and_exact_version() {
        let k = SigningKey::from_bytes(&[9; 32]);
        let key = manifest::hex(k.verifying_key().as_bytes());
        let mut r = release::Release { version: Version(2, 0, 0), sum: "a".repeat(64), notes: vec![], size: 2,
            url: String::new(), api: String::new(), page: String::new() };
        let data = format!("winrust-manifest 1\nversion v2.0.0\n{} {FILE}\n", r.sum);
        let sig = manifest::hex(&k.sign(data.as_bytes()).to_bytes());
        let ok = |r: &release::Release| signed_release(r, data.as_bytes(), &sig, &key);
        assert!(ok(&r));
        assert!(!signed_release(&r, data.as_bytes(), &sig, KEY));
        r.version = Version(3, 0, 0);
        assert!(!ok(&r));
        r.version = Version(2, 0, 0);
        r.sum = "b".repeat(64);
        assert!(!ok(&r));
    }
}
