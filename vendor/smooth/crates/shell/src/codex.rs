//! Статус готового моста WinRust. Адрес чата и остатки лимитов уточняем в фоновом потоке.
use smooth_platform::Post;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::Storage::FileSystem::{
    FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, WaitForSingleObject, INFINITE};
use windows::core::HSTRING;

#[path = "../../../../../plugins/topbar/src/island/codex_status.rs"]
mod codex_status;
#[path = "../../../../../plugins/topbar/src/island/task_summary.rs"]
mod task_summary;
mod session;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub thread: Option<String>,
    pub remaining: String,
    pub title: String,
    pub stage: String,
    pub count: u32,
    pub started: u64,
}

pub fn utc_now() -> u64 {
    task_summary::utc_now()
}

fn safe_title(title: &str) -> bool {
    let lower = title.to_ascii_lowercase();
    if lower.contains("--") || lower.split_whitespace().any(|s| s.starts_with('-') && s.len() > 1) {
        return false;
    }
    let tokens = ["sk-", "ghp_", "gho_", "ghu_", "ghs_", "ghr_", "apikey", "api-key"];
    lower.split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_').all(|word| {
        word.len() < 32 && !tokens.iter().any(|s| word.starts_with(s))
    })
}

// Метка уже прошла белый список INI. Старый мост без JSON даёт только фазу и число сессий.
fn status(label: &str, summary: Option<task_summary::Summary>) -> Option<Status> {
    let label = label.strip_prefix("Codex: ")?;
    let (stage, count) = match label.split_once(" · ") {
        Some((stage, count)) => (stage, count.parse().ok()?),
        None => (label, u32::from(!matches!(label, "готово" | "остановлен"))),
    };
    if matches!(stage, "готово" | "остановлен") && count != 0 {
        return None;
    }
    let started = summary.as_ref().map_or(0, |s| s.started);
    let title = summary.map(|s| s.title).filter(|s| safe_title(s)).unwrap_or_else(|| "Задача Codex".into());
    let stage = if stage == "готово" { "завершил" } else { stage };
    Some(Status { title, stage: stage.into(), count, started, ..Default::default() })
}

fn read() -> Option<(Status, u64)> {
    let (label, until) = codex_status::read_status()?;
    let mut card = status(&label, task_summary::read(&label, until))?;
    if card.started != 0 {
        session::enrich(&mut card, until);
    }
    (until > utc_now()).then_some((card, until))
}

struct Changes(HANDLE);

impl Changes {
    fn new(dir: &Path) -> Option<Self> {
        let flags = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE;
        let handle = unsafe { FindFirstChangeNotificationW(&HSTRING::from(dir.as_os_str()), false, flags) }.ok()?;
        (!handle.is_invalid()).then_some(Self(handle))
    }
}

impl Drop for Changes {
    fn drop(&mut self) {
        unsafe {
            let _ = FindCloseChangeNotification(self.0);
        }
    }
}

pub struct Watch(Arc<OwnedHandle>);
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = SetEvent(HANDLE(self.0.as_raw_handle()));
        }
    }
}

pub type Update = Option<(Status, u64)>;

pub fn watch(post: Post<Update>) -> Option<Watch> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join(r"WinRust\mods\settings");
    if !dir.is_absolute() {
        return None;
    }
    watch_dir(dir, read, post)
}

fn watch_dir(dir: PathBuf, read: impl Fn() -> Update + Send + 'static, post: Post<Update>) -> Option<Watch> {
    let event = unsafe { CreateEventW(None, true, false, None) }.ok()?;
    // Поток держит дескриптор до выхода из ожидания даже при выключении острова.
    let stop = Arc::new(unsafe { OwnedHandle::from_raw_handle(event.0) });
    let watch = Watch(stop.clone());
    smooth_platform::util::thread("winrust-codex", move || {
        let done = HANDLE(stop.as_raw_handle());
        let mut changes = Changes::new(&dir);
        let mut previous = None;
        loop {
            let next = read();
            if next != previous {
                post(next.clone());
                previous = next;
            }
            let Some(changed) = &changes else {
                // Мост мог ещё не создать каталог при запуске оболочки.
                if unsafe { WaitForSingleObject(done, 2000) } != WAIT_TIMEOUT {
                    return;
                }
                changes = Changes::new(&dir);
                continue;
            };
            let refresh = utc_now() + 60;
            loop {
                // Без статуса поток спит. Лимиты могут обновиться и без следующего хука.
                let timeout = if previous.is_some() { 1000 } else { INFINITE };
                let event = unsafe { WaitForMultipleObjects(&[done, changed.0], false, timeout) };
                if event == WAIT_TIMEOUT {
                    if previous.as_ref().is_some_and(|(_, until)| utc_now() >= (*until).min(refresh)) {
                        break;
                    }
                    continue;
                }
                if event == WAIT_OBJECT_0 {
                    return;
                }
                if event.0 != WAIT_OBJECT_0.0 + 1 {
                    changes = None;
                    break;
                }
                // Две атомарные замены подряд должны дать одно обновление карточки.
                if unsafe { WaitForSingleObject(done, 40) } != WAIT_TIMEOUT {
                    return;
                }
                if unsafe { FindNextChangeNotification(changed.0) }.is_err() {
                    changes = None;
                }
                break;
            }
        }
    });
    Some(watch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Требуется активный локальный мост Codex"]
    fn existing_bridge_supplies_a_live_card() {
        let (send, receive) = std::sync::mpsc::channel();
        let _watch = watch(Arc::new(move |update| {
            if let Some((s, until)) = update {
                let _ = send.send((s.count, s.started > 0, s.title != "Задача Codex", until > utc_now(), s.thread.is_some(), s.remaining));
            }
        })).expect("нет каталога статусов");
        let (sessions, started, title, fresh, thread, remaining) = receive.recv_timeout(std::time::Duration::from_secs(8)).expect("нет свежего события");
        assert!(fresh);
        println!("active={} elapsed_available={started} safe_title_available={title} thread={thread} remaining={remaining}", sessions > 0);
    }

    #[test]
    fn summary_keeps_only_card_data() {
        let summary = task_summary::Summary {
            title: "Проект: Vela Shell".into(),
            stage: "ждёт подтверждения".into(),
            count: 3,
            started: 100,
        };
        let card = status("Codex: ждёт подтверждения · 3", Some(summary)).unwrap();
        assert_eq!(card.title, "Проект: Vela Shell");
        assert_eq!(card.stage, "ждёт подтверждения");
        assert_eq!((card.started, card.count), (100, 3));
    }

    #[test]
    fn old_bridge_does_not_invent_task_name_or_duration() {
        let active = status("Codex: выполняет · 2", None).unwrap();
        assert_eq!(active.title, "Задача Codex");
        assert_eq!((active.count, active.started), (2, 0));
        assert_eq!(status("Codex: думает", None).unwrap().count, 1);
        assert_eq!(status("Codex: остановлен", None).unwrap().count, 0);
        let done = status("Codex: готово", None).unwrap();
        assert_eq!(done.stage, "завершил");
        assert_eq!(done.count, 0);
        assert!(status("Codex: готово · 2", None).is_none());
    }

    #[test]
    fn suspicious_title_is_not_forwarded() {
        assert!(safe_title("Task-panel"));
        for title in ["sk-example", "ghp_example", "build --option", "build -o result", "0123456789abcdef0123456789abcdef"] {
            let summary = task_summary::Summary { title: title.into(), stage: "думает".into(), count: 1, started: 90 };
            let card = status("Codex: думает", Some(summary)).unwrap();
            assert_eq!(card.title, "Задача Codex");
            assert_eq!(card.started, 90);
        }
    }

    #[test]
    fn watcher_wakes_on_write_expires_without_a_write_and_stops() {
        use std::{fs, sync::mpsc, sync::OnceLock, time::Duration};
        struct TestDir(PathBuf);
        impl Drop for TestDir {
            fn drop(&mut self) {
                let _ = fs::remove_file(self.0.join("marker"));
                let _ = fs::remove_dir(&self.0);
            }
        }
        let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
        fs::create_dir_all(&target).unwrap();
        let dir = target.join(format!("codex-watch-{}-{}", std::process::id(), utc_now()));
        fs::create_dir(&dir).unwrap();
        let dir = TestDir(dir);
        let marker = dir.0.join("marker");
        let read_path = marker.clone();
        let (ready, start) = mpsc::channel();
        let until = OnceLock::new();
        let read = move || {
            if !read_path.is_file() {
                let _ = ready.send(());
                return None;
            }
            let now = utc_now();
            let end = *until.get_or_init(|| now + 1);
            (now < end).then(|| (status("Codex: думает", None).unwrap(), end))
        };
        let (tx, rx) = mpsc::channel();
        let watch = watch_dir(dir.0.clone(), read, Arc::new(move |update| { let _ = tx.send(update); })).unwrap();
        let wait = Duration::from_secs(5);
        start.recv_timeout(wait).unwrap();
        fs::write(marker, b"1").unwrap();
        assert_eq!(rx.recv_timeout(wait).unwrap().unwrap().0.stage, "думает");
        assert!(rx.recv_timeout(wait).unwrap().is_none());
        drop(watch);
        assert_eq!(rx.recv_timeout(wait), Err(mpsc::RecvTimeoutError::Disconnected));
    }
}
