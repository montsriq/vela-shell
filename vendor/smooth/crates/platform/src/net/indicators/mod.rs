//! Локальные признаки подключения. Не проверяем внешние ресурсы и не разрешаем DNS.
use crate::util::{reg_text, reg_u32, text};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Unknown,
    Off,
    Routed,
    Traffic,
    Listening,
    Unavailable,
    Unverified,
}

fn tunnel(kind: u32, description: &str) -> bool {
    let name = description.to_ascii_lowercase();
    ["wintun", "wireguard", "openvpn", "tap-windows", "tailscale", "anyconnect",
        "vpn", "forticlient", "globalprotect", "sing-box", "amnezia", "cloudflare warp"]
        .iter().any(|id| name.contains(id)) || matches!(kind, 23 | 131)
}

#[derive(Default)]
pub(super) struct Traffic {
    last: Option<(u32, u64)>,
    active: Option<Instant>,
}

impl Traffic {
    pub fn vpn(&mut self) -> Status {
        // GetBestInterface только читает локальную таблицу маршрутов.
        let mut i = 0;
        let mut row = MIB_IF_ROW2::default();
        unsafe {
            if GetBestInterface(u32::from_le_bytes([1, 1, 1, 1]), &mut i) != 0 { return Status::Unknown; }
            row.InterfaceIndex = i;
            if GetIfEntry2(&mut row).is_err() { return Status::Unknown; }
        }
        if !tunnel(row.Type, &text(&row.Description)) {
            *self = Self::default();
            return Status::Off;
        }
        if row.OperStatus.0 != 1 { return Status::Unavailable; }
        self.observe(i, row.InOctets)
    }

    fn observe(&mut self, i: u32, rx: u64) -> Status {
        match self.last.replace((i, rx)) {
            Some((old, n)) if old == i && rx >= n => {
                if rx > n { self.active = Some(Instant::now()); }
            }
            _ => self.active = None,
        }
        if self.active.is_some_and(|at| at.elapsed() < Duration::from_secs(15)) { Status::Traffic } else { Status::Routed }
    }
}

fn local(value: &str) -> Option<SocketAddr> {
    let value = value.trim().to_ascii_lowercase();
    let value = value.strip_prefix("http://").or_else(|| value.strip_prefix("https://")).unwrap_or(&value);
    let addr: SocketAddr = if let Some(port) = value.strip_prefix("localhost:") {
        ([127, 0, 0, 1], port.parse().ok()?).into()
    } else { value.parse().ok()? };
    (addr.ip().is_loopback() && addr.port() != 0).then_some(addr)
}

fn proxy_status(value: &str) -> Status {
    let mut checked = Vec::new();
    for spec in value.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let endpoint = spec.split_once('=').map_or(spec, |(_, v)| v);
        let Some(addr) = local(endpoint) else { return Status::Unverified };
        if checked.contains(&addr) { continue; }
        if checked.len() >= 4 { return Status::Unverified; }
        if TcpStream::connect_timeout(&addr, Duration::from_millis(100)).is_err() { return Status::Unavailable; }
        checked.push(addr);
    }
    if checked.is_empty() { Status::Unverified } else { Status::Listening }
}

pub(super) fn proxy() -> Status {
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    if reg_text(HKEY_CURRENT_USER, KEY, "AutoConfigURL").is_some_and(|url| !url.is_empty()) {
        return Status::Unverified;
    }
    match reg_u32(HKEY_CURRENT_USER, KEY, "ProxyEnable") {
        Some(0) => Status::Off,
        Some(1) => proxy_status(&reg_text(HKEY_CURRENT_USER, KEY, "ProxyServer").unwrap_or_default()),
        _ => Status::Unknown,
    }
}
