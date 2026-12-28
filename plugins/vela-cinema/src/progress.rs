use crate::catalog::Progress;
use std::cell::{Cell, RefCell};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{ExecuteScriptCompletedHandler, FrameChildFrameCreatedEventHandler,
    FrameCreatedEventHandler, FrameDestroyedEventHandler};
use windows::core::{HSTRING, Interface, Result};

thread_local! {
    static FRAMES: RefCell<Vec<ICoreWebView2Frame2>> = const { RefCell::new(Vec::new()) };
    static SAMPLE: Cell<u64> = const { Cell::new(0) };
    static RESUME: Cell<Option<(Progress, u8)>> = const { Cell::new(None) };
}

pub fn observe(view: &ICoreWebView2_8) -> Result<()> {
    unsafe {
        view.add_FrameCreated(&FrameCreatedEventHandler::create(Box::new(|_, args| {
            remember(args);
            Ok(())
        })), &mut 0)
    }
}

fn remember(args: Option<ICoreWebView2FrameCreatedEventArgs>) {
    let Some(args) = args else { return };
    unsafe {
        let Ok(frame) = args.Frame().and_then(|f| f.cast::<ICoreWebView2Frame2>()) else { return };
        let key = frame.as_raw();
        if FRAMES.with_borrow(|frames| frames.len() >= 24 || frames.iter().any(|f| f.as_raw() == key)) { return }
        // Обработчики хранят только адрес для сравнения, сами фреймы не удерживают.
        let destroyed = FrameDestroyedEventHandler::create(Box::new(move |_, _| {
            FRAMES.with_borrow_mut(|frames| frames.retain(|f| f.as_raw() != key));
            Ok(())
        }));
        if frame.add_Destroyed(&destroyed, &mut 0).is_err() { return }
        if let Ok(parent) = frame.cast::<ICoreWebView2Frame7>() {
            let child = FrameChildFrameCreatedEventHandler::create(Box::new(move |_, args| {
                if FRAMES.with_borrow(|frames| frames.iter().any(|f| f.as_raw() == key)) { remember(args); }
                Ok(())
            }));
            let _ = parent.add_FrameCreated(&child, &mut 0);
        }
        FRAMES.with_borrow_mut(|frames| frames.push(frame));
    }
}

fn next_sample() -> u64 {
    let value = SAMPLE.get().wrapping_add(1);
    SAMPLE.set(value);
    value
}

pub fn clear() {
    next_sample();
    RESUME.set(None);
    drop(FRAMES.take());
}

pub fn set_resume(progress: Progress, series: bool) {
    let valid = (301..=86400).contains(&progress.duration) && (11..progress.duration).contains(&progress.pos);
    let known = (progress.season > 0) == series && (progress.episode > 0) == series;
    RESUME.set(valid.then_some((progress, if known { 3 } else { 0 })));
}

// Пока плеер не подтвердил переход или 30 секунд просмотра, защищаем прежнюю позицию.
fn take_resume([pos, duration, season, episode]: [u32; 4]) -> Option<(Progress, u8)> {
    let (p, attempts) = RESUME.get()?;
    let same = p.duration.abs_diff(duration) <= 1 && p.season == season && p.episode == episode;
    if pos >= 30 || (same && pos >= p.pos) {
        RESUME.set(None);
        return None;
    }
    if pos < 9 && p.season > 0 && season == 0 { return None }
    RESUME.set(Some((p, 0)));
    if same && pos < 9 && p.pos < duration && attempts > 0 { Some((p, attempts - 1)) } else { None }
}

// false означает, что медиадиапазон ещё не готов. При ручной перемотке скрипт вернёт null.
fn retry(id: u64, next: (Progress, u8), result: &str) {
    if result == "false" && SAMPLE.get() == id { RESUME.set(Some(next)); }
}

pub fn poll(view: &ICoreWebView2_8, navigation: u64) {
    let sample = next_sample();
    let script = HSTRING::from(format!("{CHECK}({sample}, null)"));
    let callback = |frame: Option<ICoreWebView2Frame2>| ExecuteScriptCompletedHandler::create(Box::new(move |hr, result| {
        if hr.is_ok() && SAMPLE.get() == sample {
            if let Some(values @ [pos, duration, season, episode]) = parse(&result) {
                let receipt = next_sample();
                crate::with_app(|a| {
                    if a.navigation.get() != navigation || a.phase.get() != crate::Phase::Ready { return }
                    let Some(next @ (p, _)) = take_resume(values) else {
                        if RESUME.get().is_none() { a.record(navigation, pos, duration, season, episode); }
                        return;
                    };
                    // Сохранённое время передаём только в тот фрейм, где нашли подходящий плеер.
                    let target = [p.pos, p.duration, p.season, p.episode];
                    let seek = HSTRING::from(format!("{CHECK}({sample}, {target:?})"));
                    let done = ExecuteScriptCompletedHandler::create(Box::new(move |hr, result| {
                        if hr.is_ok() { retry(receipt, next, &result); }
                        Ok(())
                    }));
                    unsafe {
                        match frame {
                            Some(f) => { let _ = f.ExecuteScript(&seek, &done); }
                            None => { let _ = a.view.ExecuteScript(&seek, &done); }
                        }
                    }
                });
            }
        }
        Ok(())
    }));
    let frames = FRAMES.with_borrow(Clone::clone);
    unsafe {
        let _ = view.ExecuteScript(&script, &callback(None));
        for frame in frames {
            let _ = frame.ExecuteScript(&script, &callback(Some(frame.clone())));
        }
    }
}

fn parse(result: &str) -> Option<[u32; 4]> {
    if result.len() > 64 { return None }
    let values @ [position, duration, season, episode] = serde_json::from_str::<[u32; 4]>(result).ok()?;
    let valid_time = (301..=86400).contains(&duration) && (1..duration).contains(&position);
    let valid_series = season <= 999 && episode <= 9999 && (season == 0) == (episode == 0);
    (valid_time && valid_series).then_some(values)
}

// Первый опрос запускает проверку видимости с учётом прокрутки родительских страниц.
// Никакие адреса, заголовки и тексты страницы в результат не включаются.
const CHECK: &str = r#"((id, resume) => {
    if (document.hidden) return null;
    const state = Symbol.for('vela.cinema.player');
    let video = null;
    for (const v of document.querySelectorAll('video')) {
        if (v.paused || v.ended || v.seeking || v.error || v.readyState < 3 || v.playbackRate <= 0 ||
            !v.currentSrc || !v.videoWidth || !v.videoHeight || !(v.currentTime >= 1 && v.currentTime < v.duration) ||
            !(v.duration > 300 && v.duration <= 86400)) continue;
        if (v.closest('.vjs-ad-playing,.ad-showing,.jw-flag-ads,.video-ads,.advertisement,.vast,.preroll,.midroll,[data-ad-slot],[data-ad-playing=true]') ||
            /(?:^|[/.?&_-])(?:ads?|vast|preroll|midroll|doubleclick)(?:[/.?&=_-]|$)/i.test(v.currentSrc)) continue;
        if (v.clientWidth < 160 || v.clientHeight < 90 ||
            v.checkVisibility?.({opacityProperty:true, visibilityProperty:true}) === false) continue;
        if (v[state] === undefined) {
            const watch = { visible:false, moved:false, sample:0 };
            v[state] = watch;
            const cancel = () => { watch.moved = true; };
            v.addEventListener('seeking', cancel, {once:true});
            v.addEventListener('emptied', cancel, {once:true});
            new IntersectionObserver(entries => {
                for (const e of entries) watch.visible = e.isIntersecting && e.intersectionRatio >= 0.2;
            }, {threshold:0.2}).observe(v);
        }
        if (!v[state].visible) continue;
        if (video) return null;
        video = v;
    }
    if (!video) return null;
    const labels = document.querySelectorAll('.select__item-text');
    function selected(pattern) {
        let n = 0;
        for (const el of labels) {
            const match = pattern.exec(el.textContent.trim());
            if (!match) continue;
            if (n && n !== +match[1]) return 0;
            n = +match[1];
        }
        return n;
    }
    let season = selected(/^Сезон\s+(\d{1,3})$/i);
    let episode = selected(/^Серия\s+(\d{1,4})$/i);
    if (!labels.length) {
        const info = video.closest('[data-season][data-episode]')?.dataset;
        if (info && /^\d{1,3}$/.test(info.season) && /^\d{1,4}$/.test(info.episode)) {
            season = +info.season;
            episode = +info.episode;
        }
    }
    if (!season || !episode) season = episode = 0;
    const watch = video[state], duration = Math.ceil(video.duration);
    if (!resume) {
        watch.sample = id;
        return [Math.floor(video.currentTime), duration, season, episode];
    }
    const [target, total, s, e] = resume;
    if (watch.sample !== id || watch.moved || video.currentTime >= 9 || target >= video.duration ||
        Math.abs(total - video.duration) > 1 || s !== season || e !== episode) return null;
    const played = video.played, ranges = video.seekable;
    if (!played.length) return false;
    if (played.length !== 1 || played.start(0) > 1 || played.end(0) > video.currentTime + 0.25) return null;
    for (let i = 0; i < ranges.length; ++i) {
        if (ranges.start(i) <= target && target < ranges.end(i)) {
            watch.moved = true;
            video.currentTime = target;
            return true;
        }
    }
    return false;
})"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resumes_once_at_the_start_of_the_same_episode() {
        let saved = Progress { pos: 71, duration: 3120, season: 4, episode: 1 };
        for duration in [3119, 3120, 3121] {
            set_resume(saved, true);
            assert_eq!(take_resume([8, duration, 4, 1]).map(|(p, _)| p.pos), Some(71));
            assert!(take_resume([8, duration, 4, 1]).is_none());
        }
        for sample in [[9,3120,4,1], [70,3120,4,1], [3,3118,4,1], [3,3122,4,1],
            [3,3120,4,2], [3,3120,3,1]] {
            set_resume(saved, true);
            assert!(take_resume(sample).is_none());
            assert!(take_resume([4,3120,4,1]).is_none());
        }
    }

    #[test]
    fn waits_for_episode_and_bounds_retries_when_seekable_is_empty() {
        set_resume(Progress { pos: 1520, duration: 3120, season: 4, episode: 1 }, true);
        assert!(take_resume([2,3120,0,0]).is_none());
        assert!(RESUME.get().is_some());
        for pos in [3, 5, 6] {
            let next = take_resume([pos,3120,4,1]).unwrap();
            retry(SAMPLE.get(), next, "false");
        }
        for pos in [8, 10, 29] {
            assert!(take_resume([pos,3120,4,1]).is_none());
            assert!(RESUME.get().is_some());
        }
        assert!(take_resume([30,3120,4,1]).is_none());
        assert!(RESUME.get().is_none());
    }

    #[test]
    fn cancelled_or_issued_seek_protects_progress_and_stale_reply_cannot_rearm() {
        for reply in ["null", "true"] {
            set_resume(Progress { pos: 20, duration: 720, ..Default::default() }, false);
            let next = take_resume([2,720,0,0]).unwrap();
            retry(SAMPLE.get(), next, reply);
            assert!(take_resume([4,720,0,0]).is_none());
            assert!(RESUME.get().is_some());
            assert!(take_resume([21,720,0,0]).is_none());
            assert!(RESUME.get().is_none());
            let id = SAMPLE.get();
            clear();
            retry(id, next, "false");
            assert!(RESUME.get().is_none());
        }
    }

    #[test]
    fn checks_saved_time_and_requires_known_episode_for_series() {
        let saved = Progress { pos: 11, duration: 720, ..Default::default() };
        set_resume(saved, false);
        assert!(take_resume([1,720,0,0]).is_some());
        set_resume(saved, true);
        assert!(take_resume([1,720,0,0]).is_none());
        for pos in [0, 10, 720, u32::MAX] {
            set_resume(Progress { pos, ..saved }, false);
            assert!(take_resume([1,720,0,0]).is_none());
        }
        set_resume(saved, false);
        clear();
        assert!(take_resume([1,720,0,0]).is_none());
    }

    #[test]
    fn accepts_whole_seconds_with_or_without_episode() {
        assert_eq!(parse("[71,3120,2,6]"), Some([71, 3120, 2, 6]));
        assert_eq!(parse("[1,301,0,0]"), Some([1, 301, 0, 0]));
    }

    #[test]
    fn ignores_short_or_invalid_samples() {
        for value in [
            "null", "[]", "{}", "[0,720,0,0]", "[5,300,0,0]", "[720,720,0,0]", "[721,720,0,0]",
            "[3,86401,0,0]", "[-1,720,0,0]", "[2.5,720,0,0]", "[3,720,1,0]", "[3,720,0,1]",
            "[2,720,1000,1]", "[2,720,1,10000]", "[2,720,1,2,3]", r#"[2,720,1,"2"]"#,
        ] {
            assert_eq!(parse(value), None, "{value}");
        }
    }
}
