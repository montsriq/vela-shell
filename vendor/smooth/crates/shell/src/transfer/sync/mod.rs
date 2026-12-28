//! Настройки «Кино» и переносимая часть конфигурации образуют одну версию.
use super::{file, google};
use google::{Client, Error};
use sha2::{Digest, Sha256};
use smooth_core::{config::Config, store};
use smooth_platform::util;
use std::{fs, io, path::Path};

mod app;
pub use app::State;
const SERVICE: &str = "cinema-service.txt";
const BASE: &str = "google-sync.base";

type Stamp = [u8; 32];

fn stamp(data: &[u8]) -> Stamp {
    Sha256::digest(data).into()
}

#[derive(Clone, Copy, PartialEq)]
pub struct Pair {
    local: Stamp,
    remote: Stamp,
}

// Смена файла (в том числе при появлении двух копий) требует нового сравнения.
fn version(id: &str, data: &[u8]) -> Stamp {
    Sha256::new().chain_update(id).chain_update([0]).chain_update(data).finalize().into()
}

fn versions(id: &str, pc: &[u8], drive: &[u8]) -> Pair {
    Pair { local: version(id, pc), remote: version(id, drive) }
}

#[derive(Debug, PartialEq)]
enum Plan { Same, Upload, Download, Conflict }

impl Pair {
    fn plan(self, last: Option<Stamp>, choice: Option<(Pair, bool)>) -> Plan {
        if self.local == self.remote { return Plan::Same; }
        if let Some((shown, local)) = choice {
            if self != shown { return Plan::Conflict; }
            return if local { Plan::Upload } else { Plan::Download };
        }
        if last == Some(self.remote) { Plan::Upload }
        else if last == Some(self.local) { Plan::Download }
        else { Plan::Conflict }
    }
}

fn pack(cfg: &Config, service: u8) -> io::Result<Vec<u8>> {
    let mut bytes = file::encode(cfg, &file::home())?;
    if bytes.len() >= file::LIMIT || !(b'0'..=b'2').contains(&service) { return Err(io::ErrorKind::InvalidData.into()); }
    bytes.insert(0, service);
    Ok(bytes)
}

fn unpack(bytes: &[u8], cfg: &Config) -> io::Result<(Config, u8)> {
    let (&service, data) = bytes.split_first().ok_or(io::ErrorKind::InvalidData)?;
    let next = file::decode(data, cfg, &file::home())?;
    if pack(&next, service)? != bytes { return Err(io::ErrorKind::InvalidData.into()); }
    Ok((next, service))
}

fn read_service(dir: &Path) -> io::Result<u8> {
    match fs::read(dir.join(SERVICE)) {
        Ok(bytes) => match bytes.as_slice() {
            [value @ b'0'..=b'2'] => Ok(*value),
            _ => Err(io::ErrorKind::InvalidData.into()),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(b'0'),
        Err(e) => Err(e),
    }
}

// Config::load заменяет повреждённые поля значениями по умолчанию.
// Перед отправкой сверяем полный снимок с фактически сохранённым TOML.
fn check_saved(dir: &Path, cfg: &Config, service: u8) -> Result<(), Error> {
    let text = fs::read_to_string(dir.join("config.toml")).map_err(|_| Error::Storage)?;
    // Как в Config::save: при прямом преобразовании в Table значения f32 округляются иначе.
    let expected = toml::to_string_pretty(cfg).map_err(|_| Error::Storage)?;
    if text != expected {
        let text = text.trim_start_matches('\u{feff}');
        let saved = text.parse::<toml::Table>().map_err(|_| Error::Storage)?;
        let expected = expected.parse::<toml::Table>().map_err(|_| Error::Storage)?;
        if saved != expected {
            // Подсказка для старого формата не разрешает запись. Все разделы и
            // сохранённые значения должны совпадать, кроме недостающих полей.
            let older = saved.len() == expected.len() && saved.iter().all(|(name, section)| {
                let Some(values) = section.as_table() else { return false; };
                let Some(current) = expected.get(name) else { return false; };
                !values.is_empty() && values.iter().all(|(key, value)| current.get(key) == Some(value))
            });
            if older && toml::from_str::<Config>(text).ok().as_ref() == Some(cfg) { return Err(Error::Resave); }
            return Err(Error::Storage);
        }
    }
    if read_service(dir).map_err(|_| Error::Storage)? != service { return Err(Error::Storage); }
    Ok(())
}

fn apply(dir: &Path, current: &Config, expected: Stamp, next: &Config, service: u8) -> Result<(), Error> {
    let old = read_service(dir).map_err(|_| Error::Storage)?;
    if stamp(&pack(current, old).map_err(|_| Error::Storage)?) != expected { return Err(Error::Conflict); }
    if current != next { check_saved(dir, current, old)?; }
    let path = dir.join(SERVICE);
    if old != service { store::write_atomic(&path, &[service]).map_err(|_| Error::Storage)?; }
    if current != next && file::commit(dir, current, next).is_err() {
        if old != service && read_service(dir).ok() == Some(service) {
            store::write_atomic(&path, &[old]).map_err(|_| Error::Storage)?;
        }
        return Err(Error::Storage);
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
pub enum Action { Connect, Disconnect, Check, UsePc, UseDrive }

pub enum Change {
    Disconnected,
    Synced,
    Conflict(Pair),
    Download(Stamp, Stamp, Vec<u8>),
}

pub type Outcome = Result<Change, Error>;

fn remember(digest: Stamp) -> Result<(), Error> {
    store::write_atomic(&util::data_dir().join(BASE), &digest).map_err(|_| Error::Storage)
}

fn run(action: Action, cfg: Config, seen: Option<Pair>) -> Outcome {
    let dir = util::data_dir();
    let base = dir.join(BASE);
    if action == Action::Disconnect {
        google::disconnect()?;
        return Ok(Change::Disconnected);
    }
    if action == Action::Connect {
        // Сравнивать с другой учётной записью можно только после явного выбора.
        if base.try_exists().map_err(|_| Error::Storage)? { fs::remove_file(&base).map_err(|_| Error::Storage)?; }
    }
    let last = fs::read(&base).ok().and_then(|b| Stamp::try_from(b).ok());
    let service = read_service(&dir).map_err(|_| Error::Storage)?;
    let local = pack(&cfg, service).map_err(|_| Error::Invalid)?;
    unpack(&local, &cfg).map_err(|_| Error::Invalid)?;
    let client = Client::connect(action == Action::Connect)?;
    let remote = client.fetch()?;
    if let Some(copy) = &remote {
        unpack(&copy.bytes, &cfg).map_err(|_| Error::Invalid)?;
        let pair = versions(&copy.id, &local, &copy.bytes);
        let choice = seen.map(|shown| (shown, action == Action::UsePc));
        match pair.plan(last, choice) {
            Plan::Same => {
                if last != Some(pair.local) { remember(pair.local)?; }
                return Ok(Change::Synced);
            }
            Plan::Conflict => return Ok(Change::Conflict(pair)),
            Plan::Download => return Ok(Change::Download(stamp(&local), pair.remote, copy.bytes.clone())),
            Plan::Upload => {}
        }
    } else if seen.is_some() {
        return Err(Error::Conflict);
    }
    check_saved(&dir, &cfg, service)?;
    let id = client.put(remote.as_ref(), &local)?;
    remember(version(&id, &local))?;
    Ok(Change::Synced)
}

#[cfg(test)]
mod tests;
