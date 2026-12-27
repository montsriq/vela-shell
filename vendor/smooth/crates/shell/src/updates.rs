//! Проверяем подписанную версию и хеш до запуска установщика. Источник обновлений фиксирован.
use smooth_core::release::{self, Version, FILE, REPO};
use smooth_platform::{util, web};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::process::Command;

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

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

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
