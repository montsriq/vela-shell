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

fn direct_release(data: &[u8], signature: &str, key: &str) -> Result<(Version, String)> {
    let m = manifest::verify(data, signature, key).map_err(|_| "Invalid manifest signature")?;
    let version = Version::parse(&m.version).ok_or("Invalid stable version")?;
    let [(hash, name)] = m.files.as_slice() else { return Err("Invalid file list".into()); };
    if m.version != format!("v{version}") || name != FILE { return Err("Invalid tag or file".into()); }
    Ok((version, hash.clone()))
}

fn download(verify_only: bool, api: Option<Release>) -> Result<Option<(Version, String, Vec<u8>)>> {
    let repo = format!("https://github.com/{REPO}/releases");
    let base = match &api {
        Some(r) if !verify_only && r.version <= Version::own() => return Ok(None),
        Some(r) => format!("{repo}/download/v{}", r.version),
        None => format!("{repo}/latest/download"),
    };
    let text = web::fetch(&format!("{base}/manifest.txt"), 4096, |_| {})?;
    let sig = web::fetch(&format!("{base}/manifest.sig"), 256, |_| {})?;
    let (version, hash) = direct_release(&text, std::str::from_utf8(&sig)?, KEY)?;
    if api.as_ref().is_some_and(|r| r.version != version || r.sum != hash) {
        return Err("Inconsistent release metadata".into());
    }
    if !verify_only && version <= Version::own() { return Ok(None); }
    // Файл привязан к подписанному тегу, даже если latest уже изменился.
    let url = format!("{repo}/download/v{version}/{FILE}");
    let size = api.as_ref().map_or(release::LARGEST, |r| r.size);
    let exe = web::fetch(&url, size as usize, |_| {})?;
    if api.is_some_and(|r| r.size != exe.len() as u64) || manifest::sha256_hex(&exe) != hash {
        return Err("Invalid download".into());
    }
    Ok(Some((version, hash, exe)))
}

pub fn check(verify_only: bool) -> Result<()> {
    let api = match web::get(&format!("https://api.github.com/repos/{REPO}/releases/latest")) {
        Ok(json) => Some(release::read(&json).ok_or("Invalid stable release")?),
        Err(_) if smooth_core::config::Config::load(&util::data_dir().join("config.toml")).general.direct_updates => None,
        Err(e) => return Err(e.into()),
    };
    let Some((version, sum, exe)) = download(verify_only, api)? else { return Ok(()); };
    let size = exe.len() as u64;
    if verify_only { return Ok(()); }
    let dir = util::data_dir().join("updates");
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("VelaShell-{version}-{}.exe", util::now()));
    OpenOptions::new().create_new(true).write(true).open(&path)?.write_all(&exe)?;
    drop(exe);
    // Удерживаем файл без доступа на запись и удаление от повторной проверки до запуска.
    let mut lock = OpenOptions::new().read(true).share_mode(1).open(&path)?;
    let mut bytes = vec![];
    Read::by_ref(&mut lock).take(size + 1).read_to_end(&mut bytes)?;
    if manifest::sha256_hex(&bytes) != sum { return Err("Installer changed".into()); }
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
            Note::Item(tr("Pause app banners for 15 minutes, an hour or until tomorrow.").into()),
            Note::Item(tr("Open window previews from an app's notification list.").into()),
            Note::Item(tr("Verified direct downloads are available if the GitHub API fails.").into()),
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
        body: tr("Notifications and updates").into(),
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
        let ok = |r: &release::Release| direct_release(data.as_bytes(), &sig, &key).is_ok_and(|(v, sum)| r.version == v && r.sum == sum);
        assert!(ok(&r));
        let (version, hash) = direct_release(data.as_bytes(), &sig, &key).unwrap();
        assert_eq!((version, hash), (r.version, r.sum.clone()));
        assert!(direct_release(data.as_bytes(), &sig, KEY).is_err());
        for body in [data.replace(FILE, "other.exe"), data.replace("v2.0.0", "v2.0.0-beta"),
                     format!("{data}{} extra.exe\n", r.sum)] {
            let signature = manifest::hex(&k.sign(body.as_bytes()).to_bytes());
            assert!(direct_release(body.as_bytes(), &signature, &key).is_err());
        }
        r.version = Version(3, 0, 0);
        assert!(!ok(&r));
        r.version = Version(2, 0, 0);
        r.sum = "b".repeat(64);
        assert!(!ok(&r));
    }
}
