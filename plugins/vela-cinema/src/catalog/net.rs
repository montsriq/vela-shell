use crate::sites::{SERVICES, blocked};
use std::ffi::c_void;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Cursor, Read};
use std::path::Path;
use std::time::{Duration, Instant};
use windows::core::{HSTRING, w};
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Option<Self> {
        if raw.is_null() { None } else { Some(Self(raw)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { let _ = WinHttpCloseHandle(self.0); }
    }
}

// Сеанс переиспользует TLS-соединения внутри одного потока загрузки.
thread_local! {
    static SESSION: Option<Handle> = unsafe {
        Handle::new(WinHttpOpen(w!("Vela Shell"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))
            .filter(|s| WinHttpSetTimeouts(s.0, 3000, 3000, 3000, 5000).is_ok())
    };
}

fn target(url: &str, poster: bool) -> Option<(&'static str, &str)> {
    if url.len() > 8192 || url.contains('\\') || url.chars().any(char::is_control) || blocked(url) {
        return None;
    }
    const ZONA: &[&str] = &["img1.zonapic.com", "img2.zonapic.com", "img3.zonapic.com", "img4.zonapic.com"];
    let address = url.strip_prefix("https://")?;
    let (domain, _) = address.split_once('/')?;
    let host = SERVICES.iter().find_map(|s| s.host(url))
        .or_else(|| (poster && domain=="lordfilms.day" && address[domain.len()..]
            .trim_start_matches('/').starts_with("uploads/cache/") && !address.contains("..")).then_some("lordfilms.day"))
        .or_else(|| ZONA.iter().copied().find(|&allowed| poster && allowed == domain))?;
    let path = address.strip_prefix(host)?.split('#').next()?;
    Some((host, path))
}

pub fn get(url: &str, limit: usize) -> Option<Vec<u8>> {
    fetch(target(url, false)?, limit)
}

fn fetch((host, path): (&str, &str), limit: usize) -> Option<Vec<u8>> {
    SESSION.with(|session| unsafe {
        let started = Instant::now();
        let conn = Handle::new(WinHttpConnect(session.as_ref()?.0, &HSTRING::from(host), 443, 0))?;
        let req = Handle::new(WinHttpOpenRequest(conn.0, w!("GET"), &HSTRING::from(path),
            None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        let disable = WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_REDIRECTS;
        WinHttpSetOption(Some(req.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&disable.to_ne_bytes())).ok()?;
        WinHttpSendRequest(req.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut()).ok()?;
        let (mut code, mut len) = (0u32, 4u32);
        WinHttpQueryHeaders(req.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None,
            Some(&mut code as *mut _ as _), &mut len, std::ptr::null_mut()).ok()?;
        if code != 200 { return None; }
        let mut bytes = vec![];
        let mut chunk = [0u8; 16384];
        while started.elapsed() < Duration::from_secs(12) {
            let mut n = 0;
            WinHttpReadData(req.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut n).ok()?;
            if n == 0 { return Some(bytes); }
            if n as usize > limit - bytes.len() { return None; }
            bytes.extend_from_slice(&chunk[..n as usize]);
        }
        None
    })
}

pub(super) fn decode(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(48 << 20);
    reader.limits(limits);
    let img = reader.decode().ok()?;
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 { return None; }
    let (max_w, max_h) = if w > h { (1300, 700) } else { (420, 630) };
    let img = if w > max_w || h > max_h { img.thumbnail(max_w, max_h) } else { img };
    let mut data = img.into_rgba8();
    for pixel in data.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        let alpha = pixel[3] as u16;
        if alpha != 255 {
            for c in &mut pixel[..3] { *c = ((*c as u16 * alpha + 127) / 255) as u8; }
        }
    }
    Some((data.width(), data.height(), data.into_raw()))
}

// 512 ячеек по 256 КиБ. При совпадении номера проверяем полный ключ, URL на диск не пишем.
const SLOT: usize = 256 << 10;

fn payload<'a>(entry: &'a [u8], key: &[u8; 8]) -> Option<&'a [u8]> {
    entry.strip_prefix(key.as_slice())
}

fn cached(path: &Path, key: &[u8; 8]) -> Option<(u32, u32, Vec<u8>)> {
    let file = std::fs::File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if metadata.len() > SLOT as u64 || metadata.modified().ok()?.elapsed().ok()? > Duration::from_secs(7 * 86400) {
        return None;
    }
    let mut entry = Vec::with_capacity(metadata.len() as usize);
    file.take(SLOT as u64).read_to_end(&mut entry).ok()?;
    decode(payload(&entry, key)?)
}

pub fn image(url: &str) -> Option<(u32, u32, Vec<u8>)> {
    let endpoint = target(url, true)?;
    let mut hash = DefaultHasher::new();
    endpoint.hash(&mut hash);
    let id = hash.finish();
    let key = id.to_le_bytes();
    let path = super::dir().join("posters").join(format!("{}.bin", id % 512));
    if let Some(img) = cached(&path, &key) { return Some(img); }
    let bytes = fetch(endpoint, 4 << 20)?;
    let img = decode(&bytes)?;
    if bytes.len() + key.len() <= SLOT {
        let entry = [key.as_slice(), &bytes].concat();
        let _ = winrust_common::style::write_atomic_bytes(&path, &entry);
    }
    Some(img)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_catalog_and_poster_hosts_only() {
        let url = "https://lordfilm.vc/?do=search&story=%D0%9A#top";
        assert_eq!(target(url, false), Some(("lordfilm.vc", "/?do=search&story=%D0%9A")));
        for n in 1..=4 {
            let poster = format!("https://img{n}.zonapic.com/123.jpg");
            assert!(target(&poster, true).is_some());
            assert!(target(&poster, false).is_none());
        }
        for bad in ["http://lordfilm.vc/", "https://lordfilm.vc.example/", "https://lordfilm.vc:443/",
                    "https://lordfilm.vc@other.test/", "https://name@lordfilm.vc/", "https://lordfilm.vc/\r\nX:1",
                    "https://img2.zonapic.com.bad.test/", "https://img5.zonapic.com/", "https://lordfilm.vc/popunder.js"] {
            assert!(target(bad, true).is_none(), "{bad}");
        }
    }

    #[test]
    fn images_are_premultiplied_and_limited() {
        let png = |width| {
            let img = image::RgbaImage::from_pixel(width, 1, image::Rgba([255, 0, 64, 128]));
            let mut out = Cursor::new(vec![]);
            img.write_to(&mut out, image::ImageFormat::Png).unwrap();
            out.into_inner()
        };
        assert_eq!(decode(&png(1)), Some((1, 1, vec![32, 0, 128, 128])));
        assert!(decode(&png(5000)).is_none());
        assert!(decode(b"<html>").is_none());
    }

    #[test]
    fn cache_misses_on_truncated_or_replaced_slots() {
        let key = 123u64.to_le_bytes();
        let entry = [&key[..], b"poster"].concat();
        assert_eq!(payload(&entry, &key), Some(&b"poster"[..]));
        assert_eq!(payload(&entry[..4], &key), None);
        assert_eq!(payload(&entry, &124u64.to_le_bytes()), None);
    }
}
