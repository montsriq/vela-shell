//! Настройки в закрытом каталоге приложения. Drive v2 возвращает ETag прямо в метаданных файла.
mod auth;
mod http;
#[cfg(test)]
mod tests;

use serde_json::Value;
use sha2::{Digest, Sha256};
pub use auth::{configured, connected, disconnect};

const LIMIT: usize = 1 << 20;
const LIST: &str = "/drive/v2/files?spaces=appDataFolder&maxResults=100&q=trashed%3Dfalse%20and%20title%3D%27settings.sync%27&fields=nextPageToken,incompleteSearch,items(id,etag,sha256Checksum)";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Error { Unconfigured, Auth, Cancelled, Conflict, Network, Storage, Resave, Invalid }

pub struct Client {
    access: String,
}

pub struct Remote {
    pub bytes: Vec<u8>,
    pub id: String,
    pub etag: String,
}

struct Metadata {
    id: String,
    etag: String,
    digest: String,
}

impl Metadata {
    fn matches(&self, bytes: &[u8]) -> bool {
        self.digest.eq_ignore_ascii_case(&format!("{:x}", Sha256::digest(bytes)))
    }
}

fn written(bytes: &[u8], id: &str, file: &Metadata) -> bool {
    file.id == id && file.matches(bytes)
}

fn metadata(list: &Value) -> Result<Option<Metadata>, Error> {
    if list["incompleteSearch"] == true || !list["nextPageToken"].is_null() { return Err(Error::Invalid); }
    let rows = list["items"].as_array().ok_or(Error::Invalid)?;
    // Два ПК могли одновременно создать файл. У всех один и тот же выбор, дубли не удаляем.
    let Some(item) = rows.iter().min_by_key(|row| row["id"].as_str()) else { return Ok(None) };
    let field = |key: &str| item[key].as_str().ok_or(Error::Invalid);
    let (id, tag, digest) = (field("id")?, field("etag")?, field("sha256Checksum")?);
    if id.is_empty() || id.len() > 256 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        || digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) { return Err(Error::Invalid); }
    let inner = tag.strip_prefix('"').and_then(|s| s.strip_suffix('"')).ok_or(Error::Invalid)?;
    if inner.is_empty() || inner.len() > 512 || !inner.bytes().all(|b| b.is_ascii_graphic() && b != b'"') {
        return Err(Error::Invalid);
    }
    Ok(Some(Metadata { id: id.into(), etag: tag.into(), digest: digest.into() }))
}

impl Client {
    pub fn connect(interactive: bool) -> Result<Self, Error> {
        Ok(Self { access: auth::access(interactive)? })
    }

    fn send(&self, method: &str, path: &str, headers: &str, body: &[u8]) -> Result<Vec<u8>, Error> {
        let headers = format!("Authorization: Bearer {}\r\n{headers}", self.access);
        http::drive(method, path, &headers, body)
    }

    fn find(&self) -> Result<Option<Metadata>, Error> {
        let raw = self.send("GET", LIST, "", &[])?;
        metadata(&serde_json::from_slice(&raw).map_err(|_| Error::Invalid)?)
    }

    pub fn fetch(&self) -> Result<Option<Remote>, Error> {
        let Some(file) = self.find()? else { return Ok(None) };
        let path = format!("/drive/v2/files/{}?alt=media", file.id);
        let bytes = self.send("GET", &path, "", &[])?;
        if !file.matches(&bytes) { return Err(Error::Conflict); }
        Ok(Some(Remote { id: file.id, etag: file.etag, bytes }))
    }

    pub fn put(&self, previous: Option<&Remote>, bytes: &[u8]) -> Result<String, Error> {
        if bytes.is_empty() || bytes.len() > LIMIT { return Err(Error::Invalid); }
        // Пока пользователь выбирал сторону конфликта, другая машина могла сохранить изменения.
        let response = match (self.find()?, previous) {
            (Some(now), Some(old)) if now.id == old.id && now.etag == old.etag && now.matches(&old.bytes) => {
                let path = format!("/upload/drive/v2/files/{}?uploadType=media&fields=id", now.id);
                let headers = format!("Content-Type: application/octet-stream\r\nIf-Match: {}\r\n", now.etag);
                self.send("PUT", &path, &headers, bytes)?
            }
            (None, None) => {
                let boundary = auth::random()?;
                let headers = format!("Content-Type: multipart/related; boundary={boundary}\r\n");
                let meta = r#"{"name":"settings.sync","parents":["appDataFolder"]}"#;
                let mut data = format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta}\r\n--{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n").into_bytes();
                data.extend_from_slice(bytes);
                data.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
                self.send("POST", "/upload/drive/v3/files?uploadType=multipart&fields=id", &headers, &data)?
            }
            _ => return Err(Error::Conflict),
        };
        let result: Value = serde_json::from_slice(&response).map_err(|_| Error::Invalid)?;
        let id = result["id"].as_str().ok_or(Error::Invalid)?;
        if previous.is_some_and(|old| old.id != id) || !self.find()?.is_some_and(|item| written(bytes, id, &item)) {
            return Err(Error::Conflict);
        }
        Ok(id.into())
    }
}
