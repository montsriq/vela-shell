//! Local, short-lived agent status for the compact island. Never runs commands or reads session data.
use std::io::Read;

const MAX_INI_BYTES: u64 = 4096;

fn local_seconds(value: &str) -> Option<u64> {
    if value.len() != 19 || value.as_bytes()[10] != b' ' { return None; }
    // Обе даты локальные, для разницы достаточно календаря без часового пояса.
    super::task_summary::iso_time(&format!("{}T{}Z", &value[..10], &value[11..]))
}

fn valid_label(status: &str) -> bool {
    if status.chars().count() > 36 || status.chars().any(char::is_control) { return false; }
    let Some(rest) = status.strip_prefix("Codex: ") else { return false; };
    let (label, count) = rest.split_once(" \u{b7} ").map_or((rest,None), |(a,b)| (a,Some(b)));
    if count.is_some_and(|c| c.len() > 2 || !c.bytes().all(|b| b.is_ascii_digit()) || !c.parse::<u32>().is_ok_and(|n| (2..=99).contains(&n))) { return false; }
    matches!(label,
        "думает" | "выполняет" | "ждёт подтверждения" | "подагенты" | "готово" | "остановлен" | "тест индикатора" | "инструмент")
}

fn parse_status_at(bytes: &[u8], now: &str) -> Option<(String, u64)> {
    if bytes.len() as u64 > MAX_INI_BYTES { return None; }
    let raw = std::str::from_utf8(bytes).ok()?.trim_start_matches('\u{feff}');
    let (mut status, mut until) = (None, None);
    for line in raw.lines() {
        let line = line.trim_matches(' ');
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') { continue; }
        let (key, value) = line.split_once('=')?;
        let value = value.trim_matches(' ');
        match key.trim_matches(' ') {
            "status" if status.is_none() => status = Some(value),
            "until" if until.is_none() => until = Some(value),
            _ => return None,
        }
    }
    let (status, until) = (status?, until?);
    let remaining = local_seconds(until)?.checked_sub(local_seconds(now)?)?;
    (valid_label(status) && (1..=900).contains(&remaining)).then(|| (status.to_owned(), remaining))
}

pub(super) fn read_status() -> Option<(String, u64)> {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let path = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("WinRust").join("mods").join("settings").join("agent-status.ini");
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(MAX_INI_BYTES + 1).read_to_end(&mut bytes).ok()?;
    let mut t = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut t) };
    let utc = super::task_summary::utc_now();
    let now = format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    let (label, remaining) = parse_status_at(&bytes, &now)?;
    Some((label, utc + remaining))
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: &str = "2026-12-26 15:10:00";
    fn parse(status: &str, until: &str) -> Option<String> {
        parse_status_at(format!("# Local Codex status\r\nstatus = {status}\r\nuntil = {until}\r\n").as_bytes(), NOW).map(|p| p.0)
    }
    #[test]
    fn accepts_the_bridge_and_test_labels() {
        for status in ["Codex: думает", "Codex: выполняет", "Codex: ждёт подтверждения \u{b7} 99", "Codex: подагенты", "Codex: готово", "Codex: остановлен", "Codex: тест индикатора"] {
            assert_eq!(parse(status, "2026-12-26 15:10:01").as_deref(), Some(status));
        }
    }
    #[test]
    fn rejects_lifetimes_beyond_the_bridge_limit() {
        assert!(parse("Codex: выполняет", "2026-12-26 15:25:00").is_some());
        assert!(parse("Codex: выполняет", "2026-12-26 15:25:01").is_none());
        assert!(parse("Codex: выполняет", "2027-01-01 00:00:00").is_none());
        let ini="status = Codex: думает\nuntil = 2027-01-01 00:00:05";
        assert_eq!(parse_status_at(ini.as_bytes(), "2026-12-31 23:59:55").unwrap().1, 10);
    }
    #[test]
    fn rejects_expired_invalid_and_arbitrary_text() {
        for until in ["2026-12-26 15:10:00", "2026-12-26 15:09:59", "2026-02-29 15:10:01", "2026-12-26 25:00:00", "tomorrow"] {
            assert_eq!(parse("Codex: думает", until), None);
        }
        for status in ["Claude: думает", "Codex: sensitive task", "Codex: думает \u{b7} 100", "Codex: думает\nsecret", "Codex: думает\u{202e}", "Codex: думает\t"] {
            assert_eq!(parse(status, "2026-12-26 15:10:01"), None);
        }
        assert_eq!(parse_status_at(b"status = no\nstatus = ignored\nuntil = 2027-01-01 00:00:00", NOW), None);
        assert_eq!(parse_status_at(b"until = 2027-01-01 00:00:00", NOW), None);
        assert_eq!(parse_status_at(&vec![b'a'; 4097], NOW), None);
        assert_eq!(parse_status_at(&[0xff, 0x00], NOW), None);
        assert!(local_seconds("2028-02-29 00:00:00").is_some());
    }
}
