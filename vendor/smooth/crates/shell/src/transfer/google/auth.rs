use super::{http, Error};
use serde_json::Value;
use sha2::{Digest, Sha256};
use smooth_platform::util;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};
use windows::core::PWSTR;
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::*;
use winrust_common::store::url_encode;

const CLIENT: &str = "google-desktop.json";
const TOKEN: &str = "google-refresh.dpapi";
const SCOPE: &str = "https://www.googleapis.com/auth/drive.appdata";

pub fn configured() -> bool { util::data_dir().join(CLIENT).is_file() }
pub fn connected() -> bool { util::data_dir().join(TOKEN).is_file() }

pub fn disconnect() -> Result<(), Error> {
    match std::fs::remove_file(util::data_dir().join(TOKEN)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(Error::Storage),
    }
}

fn read(name: &str, error: Error) -> Result<Vec<u8>, Error> {
    let file = std::fs::File::open(util::data_dir().join(name)).map_err(|_| error)?;
    let mut bytes = vec![];
    file.take(65537).read_to_end(&mut bytes).map_err(|_| error)?;
    if bytes.is_empty() || bytes.len() > 65536 { return Err(error); }
    Ok(bytes)
}

pub(super) fn desktop(doc: &Value) -> Result<(&str, &str), Error> {
    let client = &doc["installed"];
    let id = client["client_id"].as_str().ok_or(Error::Unconfigured)?;
    let secret = client["client_secret"].as_str().ok_or(Error::Unconfigured)?;
    let prefix = id.strip_suffix(".apps.googleusercontent.com").ok_or(Error::Unconfigured)?;
    if prefix.is_empty() || !prefix.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        || id.len() > 256 || secret.is_empty() || secret.len() > 512 { return Err(Error::Unconfigured); }
    Ok((id, secret))
}

// DPAPI текущего пользователя, с привязкой к клиенту, выдавшему токен.
pub(super) fn protect(data: &[u8], client: &[u8], encrypt: bool) -> Result<Vec<u8>, Error> {
    let blob = |b: &[u8]| CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr().cast_mut() };
    let (input, salt) = (blob(data), blob(client));
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if encrypt {
            CryptProtectData(&input, None, Some(&salt), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        } else {
            CryptUnprotectData(&input, None, Some(&salt), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        }.map_err(|_| Error::Storage)?;
        if output.pbData.is_null() { return Err(Error::Storage); }
        let bytes = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let copy = bytes.to_vec();
        bytes.fill(0);
        let _ = LocalFree(Some(HLOCAL(output.pbData.cast())));
        Ok(copy)
    }
}

pub(super) fn random() -> Result<String, Error> {
    let mut bytes = [0; 32];
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG).ok() }.map_err(|_| Error::Auth)?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

pub(super) fn challenge(verifier: &str) -> Result<String, Error> {
    let digest = Sha256::digest(verifier);
    let mut buf = [0u16; 48];
    let mut len = buf.len() as u32;
    let flags = CRYPT_STRING(CRYPT_STRING_BASE64.0 | CRYPT_STRING_NOCRLF);
    unsafe { CryptBinaryToStringW(&digest, flags, Some(PWSTR(buf.as_mut_ptr())), &mut len).ok() }.map_err(|_| Error::Auth)?;
    Ok(String::from_utf16_lossy(&buf[..len as usize]).trim_end_matches(['\0', '=']).replace('+', "-").replace('/', "_"))
}

// Код из query оставляем в исходной URL-кодировке для POST на /token.
pub(super) fn callback(path: &str, state: &str) -> Option<Result<String, Error>> {
    let query = path.strip_prefix("/?")?;
    let (mut seen, mut result) = (false, None);
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=')?;
        match key {
            "state" if !seen && value == state => seen = true,
            "error" if result.is_none() => result = Some(Err(Error::Cancelled)),
            "code" if result.is_none() && !value.is_empty() => {
                let mut bytes = value.bytes();
                while let Some(b) = bytes.next() {
                    if b == b'%' {
                        if !bytes.next()?.is_ascii_hexdigit() || !bytes.next()?.is_ascii_hexdigit() { return None; }
                    } else if !b.is_ascii_alphanumeric() && !b"-._~/".contains(&b) { return None; }
                }
                result = Some(Ok(value.into()));
            }
            "state" | "error" | "code" => return None,
            _ => {}
        }
    }
    if seen { result } else { None }
}

pub(super) fn receive(socket: &mut TcpStream, host: &str, state: &str) -> Option<Result<String, Error>> {
    let mut data = [0; 8192];
    let mut used = 0;
    let deadline = Instant::now() + Duration::from_secs(2);
    socket.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
    while Instant::now() < deadline {
        let count = socket.read(&mut data[used..]).ok()?;
        if count == 0 { break; }
        used += count;
        if !data[..used].windows(4).any(|s| s == b"\r\n\r\n") { continue; }
        let mut lines = std::str::from_utf8(&data[..used]).ok()?.lines();
        let path = lines.next()?.strip_prefix("GET ")?.strip_suffix(" HTTP/1.1")?;
        let hosts = lines.take_while(|s| !s.is_empty()).filter_map(|s| s.split_once(':'))
            .filter(|(k, _)| k.eq_ignore_ascii_case("Host")).map(|(_, v)| v.trim());
        if !hosts.eq([host]) { return None; }
        return callback(path, state);
    }
    None
}

fn login(id: &str) -> Result<String, Error> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|_| Error::Network)?;
    listener.set_nonblocking(true).map_err(|_| Error::Network)?;
    let host = listener.local_addr().map_err(|_| Error::Network)?.to_string();
    let redirect = url_encode(&format!("http://{host}/"));
    let (state, verifier) = (random()?, random()?);
    let challenge = challenge(&verifier)?;
    let scope = url_encode(SCOPE);
    let url = format!("https://accounts.google.com/o/oauth2/v2/auth?client_id={id}&redirect_uri={redirect}&response_type=code&scope={scope}&state={state}&code_challenge={challenge}&code_challenge_method=S256&access_type=offline&prompt=consent%20select_account");
    if !util::open(&url) { return Err(Error::Auth); }
    let deadline = Instant::now() + Duration::from_secs(120);
    while Instant::now() < deadline {
        let mut socket = match listener.accept() {
            Ok((socket, _)) => socket,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(_) => return Err(Error::Network),
        };
        socket.set_nonblocking(false).map_err(|_| Error::Network)?;
        let Some(result) = receive(&mut socket, &host, &state) else { continue };
        let _ = socket.set_write_timeout(Some(Duration::from_secs(1)));
        let message = smooth_core::i18n::tr("You can close this tab and return to Vela Shell.");
        let _ = write!(socket, "HTTP/1.1 200 OK\r\nCache-Control: no-store\r\nContent-Type: text/plain; charset=utf-8\r\nConnection: close\r\n\r\n{message}");
        let code = result?;
        return Ok(format!("grant_type=authorization_code&code={code}&redirect_uri={redirect}&code_verifier={verifier}"));
    }
    Err(Error::Cancelled)
}

pub(super) fn access(interactive: bool) -> Result<String, Error> {
    let doc = serde_json::from_slice(&read(CLIENT, Error::Unconfigured)?).map_err(|_| Error::Unconfigured)?;
    let (id, secret) = desktop(&doc)?;
    let grant = if interactive {
        login(id)?
    } else {
        let refresh = protect(&read(TOKEN, Error::Auth)?, id.as_bytes(), false).map_err(|_| Error::Auth)?;
        let refresh = std::str::from_utf8(&refresh).map_err(|_| Error::Auth)?;
        format!("grant_type=refresh_token&refresh_token={}", url_encode(refresh))
    };
    let raw = http::token(&format!("client_id={id}&client_secret={}&{grant}", url_encode(secret)))?;
    let result: Value = serde_json::from_slice(&raw).map_err(|_| Error::Auth)?;
    let access = result["access_token"].as_str().ok_or(Error::Auth)?;
    if access.is_empty() || !access.bytes().all(|b| b.is_ascii_graphic())
        || result["scope"].as_str().is_some_and(|s| s != SCOPE) { return Err(Error::Auth); }
    if let Some(refresh) = result["refresh_token"].as_str().filter(|s| !s.is_empty()) {
        let data = protect(refresh.as_bytes(), id.as_bytes(), true)?;
        winrust_common::style::write_atomic_bytes(&util::data_dir().join(TOKEN), &data).map_err(|_| Error::Storage)?;
    } else if interactive { return Err(Error::Auth); }
    Ok(access.into())
}
