//! Локальная классификация медиасеанса. Заголовки не записываются на диск.
use super::Session;
use windows::Media::MediaPlaybackType;

const SITES: [&str; 5] = ["YouTube", "VK Видео", "VK Video", "RUTUBE", "Vimeo"];

pub fn windows(list: &[crate::wins::Win]) -> Vec<String> {
    let mut titles: Vec<_> = list.iter().filter(|w| SITES.iter().any(|site| w.title.contains(site))).map(|w| w.title.clone()).collect();
    titles.sort_unstable();
    titles
}

fn matches_window(title: &str, windows: &[String]) -> bool {
    let title = title.trim();
    if title.is_empty() { return false; }
    windows.iter().any(|window| {
        let text = window.trim();
        let without_count = text.strip_prefix('(').and_then(|s| s.split_once(") "))
            .filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map(|(_, rest)| rest);
        let Some(suffix) = text.strip_prefix(title).or_else(|| without_count?.strip_prefix(title)) else { return false };
        let Some(site) = suffix.trim_start().strip_prefix(['-', '—', '–', '|']) else { return false };
        SITES.iter().any(|name| site.trim_start().strip_prefix(name).is_some_and(|tail| {
            let tail = tail.trim_start();
            tail.is_empty() || tail.starts_with(['-', '—', '–', '|'])
        }))
    })
}

// Браузеры могут пометить даже серию фильма как Music. Одной длительности для фильтра недостаточно.
fn browser(app: &str) -> bool {
    let app = app.to_ascii_lowercase();
    ["chrome", "msedge", "firefox", "folio", "brave", "vivaldi", "opera", "yandexbrowser"]
        .iter().any(|name| app.contains(name))
}

fn audio(title: &str) -> bool {
    ["подкаст", "podcast", "аудиокниг", "audiobook", "youtube music", "lo-fi", "lofi", "саундтрек", "soundtrack", "dj mix"]
        .iter().any(|s| title.contains(s))
}

const MOVIE_SECONDS: i64 = 20 * 60;

fn movie_candidate(app: &str, title: &str, music_tags: bool) -> bool {
    if music_tags || !browser(app) { return false; }
    let Some((name, year)) = title.trim().strip_suffix(')').and_then(|s| s.rsplit_once(" (")) else { return false };
    !name.is_empty() && year.len() == 4 && year.parse::<u16>().is_ok_and(|y| (1888..=2100).contains(&y))
        && !audio(&name.to_lowercase())
}

fn browser_video(app: &str, title: &str, music_tags: bool) -> bool {
    if music_tags || !browser(app) { return false; }
    let title = title.to_lowercase();
    if audio(&title) {
        return false;
    }
    if title.contains("смотреть онлайн") || title.contains("watch online") { return true; }
    let mut previous = "";
    for word in title.split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()) {
        let episode = |s: &str| matches!(s, "сезон" | "серия" | "серии" | "эпизод" | "season" | "episode");
        let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if episode(previous) && number(word) || number(previous) && episode(word) { return true; }
        previous = word;
    }
    false
}

#[derive(Default)]
pub(super) struct Classification {
    title: String,
    video: bool,
    web_video: bool,
    pub(super) pending_duration: bool,
}

impl Classification {
    pub fn refresh(&mut self, session: &Session, app: &str) {
        let Ok(props) = session.TryGetMediaPropertiesAsync().and_then(|a| a.join()) else { return };
        let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
        let tagged = props.Artist().is_ok_and(|s| !s.is_empty()) || props.AlbumTitle().is_ok_and(|s| !s.is_empty());
        self.web_video = browser_video(app, &title, tagged);
        self.pending_duration = !self.web_video && movie_candidate(app, &title, tagged);
        if self.title != title {
            self.title = title;
            self.video = false;
        }
        self.video |= props.PlaybackType().and_then(|t| t.Value()).ok() == Some(MediaPlaybackType::Video);
        self.check_duration(session);
    }

    pub(super) fn check_duration(&mut self, session: &Session) {
        if !self.pending_duration { return; }
        let Ok(t) = session.GetTimelineProperties() else { return };
        let (Ok(start), Ok(end)) = (t.StartTime(), t.EndTime()) else { return };
        let seconds = end.Duration.saturating_sub(start.Duration) / 10_000_000;
        if seconds > 0 {
            self.pending_duration = false;
            self.web_video = seconds >= MOVIE_SECONDS;
        }
    }

    pub fn hidden(&mut self, kind: Option<MediaPlaybackType>, windows: &[String]) -> bool {
        // Folio сообщает Music и для ролика. Запоминаем совпадение до смены записи, даже после ухода с вкладки.
        self.video |= kind == Some(MediaPlaybackType::Video) || matches_window(&self.title, windows);
        self.video || self.web_video
    }
}

#[test]
#[ignore = "Check a live browser video without recording its metadata"]
fn local_browser_video() {
    use windows::Win32::System::WinRT::*;
    unsafe { RoInitialize(RO_INIT_MULTITHREADED).unwrap(); }
    let manager = super::Manager::RequestAsync().and_then(|a| a.join()).unwrap();
    let mut matched = false;
    for session in manager.GetSessions().unwrap() {
        let app = session.SourceAppUserModelId().unwrap().to_string();
        if !browser(&app) { continue; }
        let mut item = Classification::default();
        item.refresh(&session, &app);
        if item.hidden(Some(MediaPlaybackType::Music), &[]) { matched = true; }
    }
    assert!(matched, "No browser video identified");
}

#[test]
fn year_suffix_needs_a_long_browser_track_without_music_tags() {
    let movie = |app, title, tagged, seconds| movie_candidate(app, title, tagged) && seconds >= MOVIE_SECONDS;
    let title = "Детектив (2011)";
    assert!(movie("Chrome", title, false, 5310));
    assert!(!movie("Chrome", title, false, 240));
    assert!(!movie("Chrome", title, true, 5310));
    assert!(!movie("Spotify", title, false, 5310));
    assert!(!movie("Chrome", "Подкаст (2011)", false, 5310));
    assert!(!movie("Chrome", "Lo-fi mix (2011)", false, 5310));
    assert!(!movie("Chrome", "Прямой эфир", false, 5310));
}

#[test]
fn browser_series_reported_as_music_are_filtered_without_hiding_audio() {
    let series = "Пример 1, 2, 3, 4 Сезон — смотреть онлайн";
    assert!(browser_video("Chrome", series, false));
    assert!(browser_video("Folio", "Детектив — сезон 2, серия 3", false));
    assert!(browser_video("MSEdge", "Пример (2025) смотреть онлайн в хорошем качестве", false));
    assert!(browser_video("Firefox-123", "Example Season 2 Episode 4", false));
    assert!(!browser_video("Spotify.exe", series, false));
    assert!(!browser_video("Chrome", "Сезон дождей", false));
    assert!(!browser_video("Chrome", "Песня 2 сезона", true));
    assert!(!browser_video("Chrome", "Подкаст: сезон 3", false));
    assert!(!browser_video("Chrome", "lo-fi radio 24/7", false));
    assert!(!browser_video("Chrome", "Саундтрек 2 сезон", true));
}

#[test]
fn video_needs_a_matching_track_and_a_video_site() {
    let name = "Разбор рабочего стола";
    let titles = ["(2) Разбор рабочего стола - YouTube — Folio".to_string()];
    assert!(matches_window(name, &titles));
    assert!(!matches_window("Другая запись", &titles));
    assert!(!matches_window("", &titles));
    assert!(!matches_window("стола", &titles));
    assert!(!matches_window(name, &[format!("{name} - YouTube Music - Chrome")]));
    assert!(!matches_window(name, &[format!("{name} — Spotify")]));
    assert!(matches_window(name, &[format!("{name} — VK Видео")]));
}

#[test]
fn remembers_only_the_current_video_while_the_tab_is_in_the_background() {
    let mut item = Classification { title: "Test".into(), ..Default::default() };
    assert!(!item.hidden(Some(MediaPlaybackType::Music), &[]));
    assert!(item.hidden(Some(MediaPlaybackType::Music), &["Test - YouTube".into()]));
    assert!(item.hidden(None, &[]));
    assert!(Classification::default().hidden(Some(MediaPlaybackType::Video), &[]));
}
