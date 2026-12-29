//! Файл переноса не содержит историю, локальные источники данных и ссылки календарей.
use sha2::{Digest, Sha256};
use smooth_core::config::Config;
use super::Parts;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;

pub const BACKUP: &str = "before-import.vela";
pub(super) const LIMIT: usize = 1024 * 1024;
const HEADER: &[u8] = b"Vela Shell settings v1\n";
const PARTIAL: &[u8] = b"Vela Shell settings v2\n";
const HOME: &str = "%USERPROFILE%";

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

pub(super) fn home() -> String {
    std::env::var("USERPROFILE").unwrap_or_default()
}

fn portable(c: &mut Config, from: &str, to: &str) -> io::Result<()> {
    c.feeds.calendars.clear();
    c.ai.sources.clear();
    c.ai.accounts.clear();
    let map = |p: &mut String| -> io::Result<()> {
        if p.starts_with(['\\', '/']) || p.contains(['\0', '\n', '\r']) || p.len() > 32767 {
            return Err(invalid());
        }
        if !from.is_empty() && !to.is_empty() && p.get(..from.len()).is_some_and(|s| s.eq_ignore_ascii_case(from))
            && p[from.len()..].starts_with('\\') {
            p.replace_range(..from.len(), to);
        }
        Ok(())
    };
    let bar = &mut c.bar;
    for list in [bar.pins.as_mut(), bar.start_pins.as_mut(), Some(&mut bar.hidden_apps),
        Some(&mut bar.tray_pins), Some(&mut c.games.exes)].into_iter().flatten() {
        for value in list { map(value)?; }
    }
    for (mut key, n) in std::mem::take(&mut bar.group) {
        map(&mut key)?;
        if !(1..=3).contains(&n) { return Err(invalid()); }
        bar.group.insert(key, n);
    }
    for (mut key, hide) in std::mem::take(&mut bar.hide_for) {
        map(&mut key)?;
        bar.hide_for.insert(key, hide);
    }
    for (mut key, mut path) in std::mem::take(&mut bar.icons) {
        map(&mut key)?;
        map(&mut path)?;
        bar.icons.insert(key, path);
    }
    Ok(())
}

pub(super) fn encode(cfg: &Config, user: &str) -> io::Result<Vec<u8>> {
    encode_parts(cfg, user, Parts::default())
}

fn encode_parts(cfg: &Config, user: &str, parts: Parts) -> io::Result<Vec<u8>> {
    if !parts.valid() { return Err(invalid()); }
    let mut clean = if parts == Parts::default() { cfg.clone() } else { serde_json::from_value(parts.subset(cfg)?)? };
    portable(&mut clean, user, HOME)?;
    let (mut bytes, json) = if parts == Parts::default() {
        (HEADER.to_vec(), serde_json::to_vec(&clean)?)
    } else {
        (PARTIAL.to_vec(), serde_json::to_vec(&(parts.0, parts.subset(&clean)?))?)
    };
    bytes.extend_from_slice(format!("{:x}\n", Sha256::digest(&json)).as_bytes());
    bytes.extend_from_slice(&json);
    if bytes.len() > LIMIT { return Err(invalid()); }
    Ok(bytes)
}

pub(super) fn decode(data: &[u8], local: &Config, user: &str) -> io::Result<Config> {
    Ok(decode_parts(data, local, user, Parts::default())?.0)
}

fn decode_parts(data: &[u8], local: &Config, user: &str, requested: Parts) -> io::Result<(Config, Parts)> {
    if data.len() > LIMIT { return Err(invalid()); }
    let body = data.strip_prefix(HEADER).or_else(|| data.strip_prefix(PARTIAL)).ok_or_else(invalid)?;
    let (digest, json) = body.split_at_checked(65).ok_or_else(invalid)?;
    if digest != format!("{:x}\n", Sha256::digest(json)).as_bytes() { return Err(invalid()); }
    // Не использовать терпимый Config::parse: битые разделы нельзя заменить умолчаниями.
    let (mut cfg, available) = if data.starts_with(PARTIAL) {
        let (mask, value): (u16, serde_json::Value) = serde_json::from_slice(json)?;
        let parts = Parts(mask);
        let cfg: Config = serde_json::from_value(value)?;
        if !parts.valid() || serde_json::to_vec(&(mask, parts.subset(&cfg)?))? != json { return Err(invalid()); }
        (cfg, parts)
    } else {
        let cfg: Config = serde_json::from_slice(json).map_err(|_| invalid())?;
        if serde_json::to_vec(&cfg)? != json { return Err(invalid()); }
        (cfg, Parts::default())
    };
    let selected = Parts(requested.0 & available.0);
    if !selected.valid() { return Err(io::ErrorKind::NotFound.into()); }
    let before = cfg.clone();
    cfg.repair();
    if cfg != before || cfg.weather.town.as_ref().is_some_and(|t|
        !(-90.0..=90.0).contains(&t.lat) || !(-180.0..=180.0).contains(&t.lon)) {
        return Err(invalid());
    }
    portable(&mut cfg, HOME, user)?;
    cfg.feeds.calendars.clone_from(&local.feeds.calendars);
    cfg.ai.sources.clone_from(&local.ai.sources);
    cfg.ai.accounts.clone_from(&local.ai.accounts);
    if selected != Parts::default() { cfg = selected.merge(local, &cfg)?; }
    Ok((cfg, selected))
}

#[cfg(test)]
pub fn load(path: &Path, current: &Config) -> io::Result<Config> {
    Ok(load_parts(path, current, Parts::default())?.0)
}

pub fn load_parts(path: &Path, current: &Config, parts: Parts) -> io::Result<(Config, Parts)> {
    let mut data = Vec::new();
    File::open(path)?.take(LIMIT as u64 + 1).read_to_end(&mut data)?;
    decode_parts(&data, current, &home(), parts)
}

pub fn export(path: &Path, cfg: &Config, replace: bool) -> io::Result<()> {
    export_parts(path, cfg, replace, Parts::default())
}

pub fn export_parts(path: &Path, cfg: &Config, replace: bool, parts: Parts) -> io::Result<()> {
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("vela")) {
        return Err(invalid());
    }
    let bytes = encode_parts(cfg, &home(), parts)?;
    decode_parts(&bytes, cfg, &home(), parts)?;
    // Не перезаписываем соседний .tmp или чужой файл при прерывании экспорта.
    let tmp = path.with_extension(format!("vela.{}.tmp", std::process::id()));
    let mut f = File::create_new(&tmp)?;
    let written = f.write_all(&bytes).and_then(|_| f.sync_all());
    drop(f);
    let result = written.and_then(|_| {
        if !replace && path.try_exists()? { return Err(io::ErrorKind::AlreadyExists.into()); }
        fs::rename(&tmp, path)
    });
    if result.is_err() { let _ = fs::remove_file(tmp); }
    result
}

pub fn commit(dir: &Path, current: &Config, next: &Config) -> io::Result<()> {
    export(&dir.join(BACKUP), current, true)?;
    next.save(&dir.join("config.toml"))
}
#[cfg(test)]
mod tests;
