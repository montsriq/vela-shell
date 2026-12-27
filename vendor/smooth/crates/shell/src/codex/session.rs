//! Только локальные метаданные. Связь с задачей — тот же хеш, что и у установленного хука.
use super::{task_summary::iso_time, utc_now, Status};
use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

fn selected<'a>(state: &'a Value, s: &Status, until: u64) -> Option<&'a str> {
    let kind = match s.stage.as_str() {
        "думает" => "thinking",
        "выполняет" => "tool",
        "подагенты" => "agent",
        "ждёт подтверждения" => "approval",
        "завершил" => "done",
        "остановлен" => "stopped",
        _ => return None,
    };
    let mut matches = state.as_object()?.iter().filter(|(_, v)| {
        v["kind"] == kind && v["started"].as_u64().map(|n| n / 1000) == Some(s.started)
            && v["expires"].as_u64().map(|n| n / 1000) == Some(until)
    });
    let (key, _) = matches.next()?;
    (matches.next().is_none() && key.len() == 24).then_some(key)
}

fn uuid(id: &str) -> bool {
    id.len() == 36 && id.bytes().enumerate().all(|(i, b)| {
        if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() }
    })
}

fn resolve(s: &Status, until: u64, home: &Path) -> Option<(String, PathBuf)> {
    let state = PathBuf::from(std::env::var_os("APPDATA")?).join(r"WinRust\codex-status\state.json");
    let file = std::fs::File::open(state).ok()?;
    let state = serde_json::from_reader(file.take(128 * 1024)).ok()?;
    let hash = selected(&state, s, until)?;
    let db = smooth_platform::sqlite::Db::open(&home.join("state_5.sqlite"))?;
    let rows = db.rows(c"SELECT id,rollout_path FROM threads WHERE archived=0 ORDER BY updated_at DESC LIMIT 128", 0)?;
    for row in rows {
        let [id, path] = row.as_slice() else { continue };
        if uuid(id) && &winrust_common::store::sha256_hex(id.as_bytes())[..24] == hash {
            return Some((id.clone(), path.into()));
        }
    }
    None
}

fn limits(data: &[u8], now: u64) -> String {
    for line in data.rsplit(|b| *b == b'\n') {
        if line.len() > 16384 || !line.starts_with(br#"{"timestamp":"#) { continue; }
        let Ok(line) = std::str::from_utf8(line) else { continue };
        if !line.contains(r#""type":"token_count""#) { continue; }
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let rates = &v["payload"]["rate_limits"];
        if v["type"] != "event_msg" || v["payload"]["type"] != "token_count" || rates["limit_id"] != "codex" { continue; }
        let Some(seen) = v["timestamp"].as_str().and_then(iso_time) else { continue };
        if seen > now + 30 || now.saturating_sub(seen) > 900 { return String::new(); }
        // Для старых журналов общий парсер подставляет периоды. Здесь показываем только явные.
        if ["primary", "secondary"].iter().any(|k| rates[*k].is_object() && !rates[*k]["window_minutes"].is_number()) {
            return String::new();
        }
        let Some(plan) = smooth_core::usage::codex(line, seen as i64) else { return String::new() };
        return plan.windows.iter().filter_map(|w| {
            if w.resets_at <= now as i64 || !(0.0..=100.0).contains(&w.used) { return None; }
            let period = match w.length {
                604800 => "Неделя".to_owned(),
                n if n > 0 && n % 3600 == 0 => format!("{} ч", n / 3600),
                n if n > 0 && n % 60 == 0 => format!("{} мин", n / 60),
                _ => return None,
            };
            Some(format!("{period} {:.0}%", 100.0 - w.used))
        }).collect::<Vec<_>>().join("   ");
    }
    String::new()
}

fn quota(home: &Path, path: &Path, id: &str) -> Option<String> {
    // Только штатный журнал выбранной сессии, даже если индекс подменён.
    let sessions = home.join("sessions");
    if !Path::new(path.to_str()?.trim_start_matches(r"\\?\")).starts_with(&sessions) { return None; }
    let sessions = sessions.canonicalize().ok()?;
    let path = path.canonicalize().ok()?;
    let name = path.file_name()?.to_str()?;
    if !path.starts_with(sessions) || !name.starts_with("rollout-") || !name.ends_with(&format!("-{id}.jsonl")) { return None; }
    let mut file = std::fs::File::open(path).ok()?;
    let mut tail = Vec::new();
    const MAX: u64 = 256 * 1024;
    file.seek(SeekFrom::Start(file.metadata().ok()?.len().saturating_sub(MAX))).ok()?;
    file.take(MAX).read_to_end(&mut tail).ok()?;
    Some(limits(&tail, utc_now()))
}

pub(super) fn enrich(s: &mut Status, until: u64) {
    let home = std::env::var_os("CODEX_HOME").map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".codex")));
    let Some(home) = home.filter(|p| p.is_absolute()) else { return };
    if let Some((id, path)) = resolve(s, until, &home) {
        s.remaining = quota(&home, &path, &id).unwrap_or_default();
        s.thread = Some(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_unique_matching_bridge_entry_can_open_a_thread() {
        let s = Status { stage: "думает".into(), started: 100, ..Default::default() };
        let entry = serde_json::json!({"kind":"thinking","started":100234,"expires":400234});
        let hash = "ace0ace0ace0ace0ace0ace0";
        let mut state = serde_json::json!({(hash): entry});
        assert_eq!(selected(&state, &s, 400), Some(hash));
        assert_eq!(selected(&state, &s, 401), None);
        state["different"] = entry;
        assert_eq!(selected(&state, &s, 400), None);
        assert!(uuid("00000000-0000-0000-0000-000000000001"));
        assert!(!uuid("00000000-0000-0000-0000-0000000000?1"));
    }

    #[test]
    fn actual_windows_only_and_no_untrusted_or_stale_values() {
        let event = r#"{"timestamp":"2026-01-01T00:00:00Z","type":"event_msg","payload":{"type":"token_count","rate_limits":{"limit_id":"codex","primary":{"window_minutes":10080,"used_percent":40.0,"resets_at":1767300000}}}}"#;
        let now = 1767225601;
        assert_eq!(limits(event.as_bytes(), now), "Неделя 60%");
        assert!(limits(event.replace("window_minutes", "missing").as_bytes(), now).is_empty());
        assert!(limits(event.as_bytes(), now + 901).is_empty());
        let two = event.replace("\"primary\":", r#""secondary":{"window_minutes":300,"used_percent":85,"resets_at":1767300000},"primary":"#);
        assert_eq!(limits(two.as_bytes(), now), "Неделя 60%   5 ч 15%");
        for bad in [event.replace("codex","other"), event.replace("40.0","110"), event.replace("event_msg","response_item"), event.replace("10080","0")] {
            assert!(limits(bad.as_bytes(), now).is_empty());
        }
        assert!(limits(event.as_bytes(), 1767300000).is_empty());
    }
}
