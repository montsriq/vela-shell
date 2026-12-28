//! Запросы с секретами отправляем только на фиксированные узлы Google без переадресации.
use super::Error;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, Error> {
        if raw.is_null() { Err(Error::Network) } else { Ok(Self(raw)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { let _ = WinHttpCloseHandle(self.0); }
    }
}

pub(super) fn status(code: u32) -> Result<(), Error> {
    match code {
        200 | 201 => Ok(()),
        400 | 401 | 403 => Err(Error::Auth),
        404 | 409 | 412 => Err(Error::Conflict),
        _ => Err(Error::Network),
    }
}

pub(super) fn token(body: &str) -> Result<Vec<u8>, Error> {
    request(w!("oauth2.googleapis.com"), "POST", "/token", "Content-Type: application/x-www-form-urlencoded\r\n", body.as_bytes())
}

pub(super) fn drive(method: &str, path: &str, headers: &str, body: &[u8]) -> Result<Vec<u8>, Error> {
    request(w!("www.googleapis.com"), method, path, headers, body)
}

fn request(host: PCWSTR, method: &str, path: &str, headers: &str, body: &[u8]) -> Result<Vec<u8>, Error> {
    let net = |_| Error::Network;
    let headers: Vec<u16> = headers.encode_utf16().collect();
    let size = u32::try_from(body.len()).map_err(|_| Error::Invalid)?;
    let deadline = Instant::now() + Duration::from_secs(30);
    unsafe {
        let session = Handle::new(WinHttpOpen(w!("Vela Shell"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 10000).map_err(net)?;
        let conn = Handle::new(WinHttpConnect(session.0, host, 443, 0))?;
        let req = Handle::new(WinHttpOpenRequest(conn.0, &HSTRING::from(method), &HSTRING::from(path),
            None, None, null(), WINHTTP_FLAG_SECURE))?;
        let disable = WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_AUTHENTICATION;
        WinHttpSetOption(Some(req.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&disable.to_ne_bytes())).map_err(net)?;
        let data = (!body.is_empty()).then_some(body.as_ptr().cast());
        WinHttpSendRequest(req.0, Some(&headers), data, size, size, 0).map_err(net)?;
        WinHttpReceiveResponse(req.0, null_mut()).map_err(net)?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(req.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None,
            Some(&mut code as *mut _ as _), &mut n, null_mut()).map_err(net)?;
        status(code)?;
        let mut bytes = vec![];
        let mut buf = [0u8; 16384];
        loop {
            if Instant::now() >= deadline { return Err(Error::Network); }
            WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n).map_err(net)?;
            if n == 0 { return Ok(bytes); }
            if bytes.len() + n as usize > super::LIMIT { return Err(Error::Invalid); }
            bytes.extend_from_slice(&buf[..n as usize]);
        }
    }
}
