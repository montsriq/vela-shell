//! Используем уже работающий индекс WinRust. Сервер не запускаем.
use smooth_platform::files::Hit;
use std::path::{Component, Path, Prefix};
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc};
use std::time::Duration;
use winrust_common::search;

fn valid_query(query: &str) -> bool {
    !query.trim().is_empty() && query.len() <= search::REQUEST_MAX && !query.chars().any(char::is_control)
}

fn local_name(path: &str) -> Option<&str> {
    let mut parts = Path::new(path).components();
    let Component::Prefix(prefix) = parts.next()? else { return None };
    if !matches!(prefix.kind(), Prefix::Disk(_)) || parts.next()? != Component::RootDir {
        return None;
    }
    if parts.any(|part| !matches!(part, Component::Normal(_))) || path[2..].contains([':', '"']) || path.chars().any(char::is_control) {
        return None;
    }
    Path::new(path).file_name()?.to_str()
}

/// Резервный поиск Windows должен соблюдать те же исключения на всех дисках.
pub fn visible(mut hits: Vec<Hit>, rules: &[search::Exclude]) -> Vec<Hit> {
    if !rules.is_empty() {
        hits.retain(|hit| {
            let path = hit.path.replace('/', "\\");
            !search::hidden(rules, path.strip_prefix(r"\\?\").unwrap_or(&path))
        });
    }
    hits
}

fn indexed(query: &str, max: usize, rules: &[search::Exclude]) -> Option<Vec<Hit>> {
    let mut found = false;
    let mut paths = Vec::new();
    for drive in search::drive_letters() {
        if let Some(Ok(reply)) = search::ask_excluding(drive, query, rules) {
            found = true;
            paths.extend(reply.lines().filter(|p| local_name(p).is_some()).map(str::to_owned));
        }
    }
    if !found {
        return None;
    }
    search::sort_paths(&mut paths, query);
    Some(paths.into_iter().filter_map(|path| {
        let name = local_name(&path)?.to_string();
        let folder = std::fs::metadata(&path).ok()?.is_dir();
        Some(Hit { name, path, folder })
    }).take(max).collect())
}

/// Медленная служба не задерживает ввод и не накапливает потоки на каждом нажатии.
pub fn search_files(query: &str, max: usize, rules: Vec<search::Exclude>) -> Option<Vec<Hit>> {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if !valid_query(query) || BUSY.swap(true, Ordering::AcqRel) {
        return None;
    }
    let (tx, rx) = mpsc::sync_channel(1);
    let query = query.to_string();
    let request = std::thread::Builder::new().name("winrust-index".into()).spawn(move || {
        let hits = indexed(&query, max, &rules);
        BUSY.store(false, Ordering::Release);
        let _ = tx.send(hits);
    });
    if request.is_err() {
        BUSY.store(false, Ordering::Release);
        return None;
    }
    rx.recv_timeout(Duration::from_millis(100)).ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_fallback_filters_the_profile_and_other_drives() {
        let rules = search::parse_excludes("C:\\Users\\Test\\Private\nD:\nРабота\\Черновики");
        let hit = |path: &str| Hit { name: "test".into(), path: path.into(), folder: false };
        let home = vec![hit(r"C:\Users\Test\PRIVATE\test"), hit(r"C:\Users\Test\Public\test")];
        let more = vec![hit(r"D:\test"), hit(r"F:\Работа\черновики\test"), hit("F:/Работа/Черновики/test"), hit(r"F:\Общие\test")];
        assert_eq!(visible(home.clone(), &[]), home);
        let mut results = visible(home, &rules);
        assert_eq!(results, [hit(r"C:\Users\Test\Public\test")]);
        results.extend(visible(more, &rules));
        assert_eq!(results, [hit(r"C:\Users\Test\Public\test"), hit(r"F:\Общие\test")]);
    }

    #[test]
    fn no_command_or_network_path_can_be_a_file_hit() {
        for path in [r"..\relative", r"\\remote\files\a", "https://example.net", "ms-settings:", r"C:\a\..\b", r"C:\a:b", r"C:\", "... 10 more"] {
            assert!(local_name(path).is_none());
        }
        assert_eq!(local_name(r"F:\Мои документы\План.txt"), Some("План.txt"));
    }

    #[test]
    fn queries_have_one_line_and_fit_the_service_buffer() {
        assert!(!valid_query("two\nlines"));
        assert!(!valid_query(&"a".repeat(search::REQUEST_MAX + 1)));
        assert!(!valid_query(" "));
        assert!(valid_query("проект кухни"));
    }
}
