//! Верхний остров. Компактный режим и раскрытие выбирают одну и ту же карточку.
mod activity;
mod strip;
pub use activity::{extra, Brief, Extra};
use super::home;
use crate::codex::{utc_now, Status};
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_compose::painter::Shared;
use smooth_core::date::{countdown, minutes};
use smooth_core::i18n::{capital, tr};
use smooth_core::Rect;
use std::rc::Rc;

pub const DOT_WIDTH: f32 = 566.0;
const ROW: f32 = 58.0;
const CODEX_GAP: f32 = 8.0;
const CARDS: [(Card, &str); 4] = [
    (Card::Codex, "Codex"),
    (Card::Media, "Медиа"),
    (Card::Time, "Время"),
    (Card::Notifications, "Уведомления"),
];

pub fn cycle(st: &State, steps: i32) -> Card {
    let current = st.top_card.unwrap_or_else(|| preferred(st));
    let i = CARDS.iter().position(|(c, _)| *c == current).unwrap_or_default();
    CARDS[(i as i32 - steps).rem_euclid(CARDS.len() as i32) as usize].0
}

pub fn preferred(st: &State) -> Card {
    if let Some(card) = st.cfg.general.top_pin {
        card
    } else if st.track.as_ref().is_some_and(|t| t.playing) {
        Card::Media
    } else if st.codex.is_some() {
        Card::Codex
    } else {
        Card::Time
    }
}

fn elapsed(status: &Status, now: u64) -> Option<String> {
    if status.started == 0 || status.count == 0 {
        return None;
    }
    Some(countdown(now.checked_sub(status.started)? as i64))
}

pub fn title(st: &State, card: Option<Card>) -> String {
    let active = card.unwrap_or_else(|| preferred(st));
    if let (Card::Codex, Some(s)) = (active, &st.codex) {
        let limits = if s.remaining.is_empty() { String::new() } else { format!(". Осталось {}", s.remaining) };
        if card.is_none() { return format!("Codex. {}. Активных сессий {}{limits}", s.stage, s.count); }
        let duration = elapsed(s, utc_now()).unwrap_or_default();
        return format!("Codex. {}. {}. Активных сессий {}. {duration}{limits}", s.title, s.stage, s.count);
    }
    CARDS.iter().find(|c| c.0 == active).map_or("WinRust", |c| c.1).into()
}

pub fn size(st: &State, sh: &Shared, card: Option<Card>) -> (f32, f32) {
    if card.is_some() {
        let shelf = matches!(extra(st), Extra::Shelf | Extra::Drop);
        let link = card == Some(Card::Codex) && st.codex.as_ref().is_some_and(|s| s.thread.is_some());
        return (if st.cfg.general.top_dot { DOT_WIDTH } else { 506.0 }, 204.0 + strip::height(st) + if shelf { 50.0 } else { 0.0 } + if link { 46.0 } else { 0.0 });
    }
    if st.cfg.general.top_line { return (112.0, 10.0); }
    (compact_width(st, |s, size, weight| sh.measure(s, size, weight, None).0.ceil()), 38.0)
}

fn compact_width(st: &State, measure: impl Fn(&str, f32, u16) -> f32) -> f32 {
    let auto = st.cfg.general.top_auto_width;
    let extra = extra(st).width();
    let main = preferred(st);
    let w = match main {
        Card::Codex => {
            let stage = st.codex.as_ref().map_or("Нет задач", |s| s.stage.as_str());
            let digits = st.codex.as_ref().filter(|s| !s.remaining.is_empty())
                .map_or(0.0, |s| measure(&s.remaining, 12.0, 600) + 14.0);
            let base = if auto {
                24.0 + 18.0 + 8.0 + measure("Codex", 13.0, 600) + CODEX_GAP + measure(stage, 12.5, 400)
            } else { 232.0 };
            base + digits
        }
        Card::Media => st.track.as_ref().map_or(232.0, |t| {
            if auto { 162.0 + measure(&t.title, 13.0, 600).clamp(54.0, 268.0) } else { 318.0 }
        }),
        Card::Time if auto && st.timer.is_none() => 2.0 * (12.0 + 18.0 + 8.0) + measure(&st.clock(minutes(st.now)), 13.0, 600),
        Card::Notifications if auto => 90.0 + measure(tr("Notifications"), 13.0, 600),
        Card::Time if st.timer.is_none() => 144.0,
        Card::Time => 172.0,
        Card::Notifications => 232.0,
    };
    w + strip::width(st) + extra + if extra > 0.0 && main != Card::Media { 10.0 } else { 0.0 }
        + if st.cfg.general.top_pin.is_some() { 20.0 } else { 0.0 }
}

pub fn draw(ui: &mut Ui, card: Option<Card>) {
    if crate::dot::active() { return crate::dot::header(ui); }
    let Some(active) = card else { return compact(ui) };
    let mut a = ui.p.area().inset(18.0, 18.0);
    if matches!(extra(ui.st), Extra::Shelf | Extra::Drop) {
        activity::shelf(ui, a.cut_bottom(40.0), true);
        a.cut_bottom(10.0);
    }
    let items = CARDS.map(|(c, name)| (name.to_owned(), c == active, Act::Card(c)));
    // Под курсором после раскрытия остаётся текст, а не случайная кнопка.
    let mut foot = a.cut_bottom(42.0);
    let pin = foot.cut_right(42.0);
    foot.cut_right(8.0);
    if ui.st.cfg.general.top_dot {
        ui.button(foot.cut_left(52.0), None, "DOT", Kind::Normal, Act::Dot).tip = Some(tr("Chat with your dot").into());
        foot.cut_left(8.0);
    }
    ui.segments(foot, &items);
    let pinned = ui.st.cfg.general.top_pin == Some(active);
    let label = if pinned { tr("Unpin") } else { tr("Keep") };
    let next = (!pinned).then_some(active);
    ui.p.fill(pin, 12.0, if pinned { ui.c.accent } else { ui.c.well });
    ui.p.icon(if pinned { g::UNPIN } else { g::PIN }, pin, 16.0, if pinned { ui.c.on_accent } else { ui.c.text });
    let button = ui.spot(pin, label, 12.0, Act::Set(Rc::new(move |cfg| cfg.general.top_pin = next)));
    button.role = Role::Toggle(pinned);
    button.tip = Some(label.into());
    a.cut_bottom(10.0);
    strip::expanded(ui, &mut a);
    match active {
        Card::Codex => codex(ui, a),
        Card::Media if ui.st.track.is_some() => home::media(ui, a),
        Card::Media => ui.empty(a, g::HEADPHONES, "Нет воспроизведения", "Включите музыку или видео"),
        Card::Time => clock(ui, a),
        Card::Notifications => notifications(ui, a),
    }
}

fn symbol(ui: &mut Ui, s: &Status, r: Rect) {
    let c = ui.c;
    match s.stage.as_str() {
        "ждёт подтверждения" => ui.p.icon(g::INFO, r, 16.0, c.warn),
        "завершил" => ui.p.icon(g::CHECK, r, 16.0, c.good),
        "остановлен" => ui.p.icon(g::PAUSE, r, 16.0, c.dim),
        _ if !ui.st.look.animations => draw_sprite(ui.p, &c, &Drawn::Orbit, r.center(18.0, 18.0)),
        _ => ui.out.sprites.push(Sprite { key: "codex".into(), r: r.center(18.0, 18.0), draw: Drawn::Orbit, magnify: false }),
    }
}

fn compact(ui: &mut Ui) {
    if ui.st.cfg.general.top_line {
        let r = ui.p.area();
        ui.spot(r, &title(ui.st, None), r.h / 2.0, Act::Card(preferred(ui.st)));
        ui.p.fill(r.center(52.0, 2.0), 1.0, ui.c.dim);
        return;
    }
    let (st, c) = (ui.st, ui.c);
    let card = preferred(st);
    let r = ui.p.area();
    let mut a = r.inset(12.0, 0.0);
    if st.cfg.general.top_pin.is_some() {
        ui.p.icon(g::PIN, a.cut_left(16.0), 12.0, c.accent);
        a.cut_left(4.0);
    }
    let mut open = r;
    let strip = strip::width(st);
    open.cut_right(strip);
    strip::compact(ui, a.cut_right(strip));
    let activity = extra(st);
    let width = activity.width();
    open.cut_right(width);
    activity.draw(ui, a.cut_right(width));
    if card == Card::Media && st.track.is_some() {
        open.cut_right(108.0);
    } else if width > 0.0 {
        // Зона раскрытия заканчивается перед разделителем второй активности.
        open.cut_right(12.0);
        a.cut_right(10.0);
    }
    ui.spot(open, &title(st, None), r.h / 2.0, Act::Card(card));
    if card == Card::Media {
        return compact_media(ui, a);
    }
    let icon = a.cut_left(18.0);
    a.cut_left(8.0);
    if card == Card::Codex {
        if let Some(s) = &st.codex {
            symbol(ui, s, icon);
            if !s.remaining.is_empty() {
                let w = ui.p.measure(&s.remaining, 12.0, 600).ceil();
                ui.right(&s.remaining, a.cut_right(w), 12.0, 600, c.accent);
                ui.p.fill(a.cut_right(14.0).center(1.0, 14.0), 0.5, c.line);
            }
        } else {
            ui.p.icon(g::WINDOW, icon, 15.0, c.dim);
        }
        let label = ui.p.measure("Codex", 13.0, 600).ceil();
        ui.text("Codex", a.cut_left(label + CODEX_GAP), 13.0, 600, c.text);
        ui.text(st.codex.as_ref().map_or("Нет задач", |s| &s.stage), a, 12.5, 400, c.dim);
    } else if card == Card::Notifications {
        ui.p.icon(g::BELL, icon, 15.0, c.accent);
        ui.text(tr("Notifications"), a, 13.0, 600, c.text);
        let count = if st.notes_denied { "—".into() } else { st.unread().to_string() };
        ui.right(&count, a, 12.5, 600, c.dim);
    } else if let Some(t) = &st.timer {
        ui.p.icon(if t.paused.is_some() { g::PAUSE } else { g::TIMER }, icon, 15.0, c.accent);
        ui.text("Таймер", a.cut_left(54.0), 13.0, 600, c.text);
        ui.right(&countdown(t.left().as_secs_f32().ceil() as i64), a, 12.5, 600, c.dim);
    } else {
        ui.p.icon(g::CLOCK, icon, 15.0, c.accent);
        let bell = a.cut_right(icon.w);
        a.cut_right(8.0);
        ui.center(&st.clock(minutes(st.now)), a, 13.0, 600, c.text);
        ui.p.icon(g::BELL, bell, 14.0, c.dim);
        if !st.notes_denied && st.unread() > 0 {
            ui.p.circle(bell.cx() + 6.0, bell.cy() - 6.0, 3.0, c.accent);
        }
    }
}

fn draw_cover(ui: &Ui, cover: Rect) {
    if let Some((_, image, _)) = &ui.st.cover {
        ui.p.image(image, cover, 7.0, 1.0);
    } else {
        ui.p.icon(g::HEADPHONES, cover, 16.0, ui.c.accent);
    }
}

fn compact_media(ui: &mut Ui, mut a: Rect) {
    use smooth_platform::media::Cmd;
    let (st, c) = (ui.st, ui.c);
    draw_cover(ui, a.cut_left(26.0).center(26.0, 26.0));
    a.cut_left(8.0);
    let Some(t) = &st.track else { return ui.text("Нет воспроизведения", a, 13.0, 600, c.dim) };
    let mut keys = a.cut_right(96.0);
    a.cut_right(8.0);
    ui.text(&t.title, a, 13.0, 600, c.text);
    let prev = keys.cut_left(32.0).center(32.0, 32.0);
    let next = keys.cut_right(32.0).center(32.0, 32.0);
    if t.can_prev { ui.icon_button(prev, g::PREV, tr("Previous"), Act::Media(Cmd::Prev)); }
    if t.can_next { ui.icon_button(next, g::NEXT, tr("Next"), Act::Media(Cmd::Next)); }
    let (glyph, name) = if t.playing { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Play")) };
    ui.p.icon(glyph, keys, 16.0, c.text);
    ui.spot(keys.center(32.0, 32.0), name, 16.0, Act::Media(Cmd::Toggle));
}

fn codex(ui: &mut Ui, mut r: Rect) {
    let Some(s) = &ui.st.codex else {
        return ui.empty(r, g::WINDOW, "Нет активных сессий", "Здесь появится статус задачи Codex");
    };
    let c = ui.c;
    if let Some(id) = &s.thread {
        let mut row = r.cut_bottom(46.0);
        row.cut_top(10.0);
        let button = row.cut_right(172.0);
        ui.button(button, Some(g::WINDOW), "Открыть сессию", Kind::Normal, Act::Url(format!("codex://threads/{id}")));
        if !s.remaining.is_empty() {
            row.cut_right(8.0);
            let label = "Осталось";
            let w = ui.p.measure(label, 12.5, 400).ceil() + 8.0;
            ui.text(label, row.cut_left(w), 12.5, 400, c.dim);
            ui.text(&s.remaining, row, 13.0, 600, c.text);
        }
    }
    ui.card(r);
    let mut a = r.inset(16.0, 14.0);
    let mut top = a.cut_top(24.0);
    symbol(ui, s, top.cut_left(20.0));
    top.cut_left(8.0);
    ui.text(&capital(&s.stage), top, 13.0, 600, c.dim);
    let task = a.cut_top(40.0);
    if ui.p.measure(&s.title, 19.0, 600) > task.w {
        let h = ui.p.shared().measure(&s.title, 15.0, 600, Some(task.w)).1.ceil().min(task.h);
        ui.p.text(&s.title, task.center(task.w, h), TextStyle { wrap: true, ..Ui::style(15.0, 600, c.text, Align::Left) });
    } else {
        ui.text(&s.title, task, 19.0, 600, c.text);
    }
    let label = "Активных сессий";
    let w = ui.p.measure(label, 12.5, 400).ceil() + 8.0;
    ui.text(label, a.cut_left(w), 12.5, 400, c.dim);
    ui.text(&s.count.to_string(), a.cut_left(40.0), 14.5, 600, c.text);
    if let Some(duration) = elapsed(s, utc_now()) {
        let w = ui.p.measure(&duration, 14.5, 600) + 8.0;
        ui.right(&duration, a.cut_right(w), 14.5, 600, c.text);
        ui.right("В работе", a, 12.5, 400, c.dim);
    }
}

fn clock(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut top = a.cut_top(52.0).inset(10.0, 0.0);
    let date = st.today();
    ui.text(&st.clock(minutes(st.now)), top.cut_left(154.0), 30.0, 600, c.text);
    ui.right(&format!("{:02}.{:02}.{}", date.d, date.m, date.y), top, 14.5, 400, c.dim);
    a.cut_top(12.0);
    if st.timer.is_some() {
        return home::timer(ui, a);
    }
    // У окна нет текстового фокуса. Пресеты запускают общий таймер Smooth.
    let mut keys = a.inset(0.0, 6.0);
    let m = st.cfg.home.focus_minutes;
    ui.button(keys.cut_right(118.0), Some(g::FOCUS), &format!("{} {m}", tr("Focus")), Kind::Primary, Act::Focus);
    keys.cut_right(8.0);
    for (r, n) in keys.columns(3, 8.0).into_iter().zip([5, 15, 30]) {
        ui.button(r, None, &format!("{n} мин"), Kind::Normal, Act::Timer(n * 60)).label = format!("Таймер на {n} мин");
    }
}

fn notifications(ui: &mut Ui, mut a: Rect) {
    if ui.st.notes_denied {
        let b = a.cut_bottom(38.0);
        ui.empty(a, g::BELL, "Уведомления недоступны", "Разрешите доступ в настройках Windows");
        ui.button(b.center(170.0, 36.0), None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
    } else if ui.st.notes.is_empty() {
        ui.empty(a, g::BELL, "Нет уведомлений", "Новые уведомления появятся здесь");
    } else {
        ui.out.body = Some((a, ROW * ui.st.unread() as f32));
    }
}

fn source(name: &str) -> &str {
    let name = name.trim();
    if name.is_empty() || name.contains(['/', '\\', ':', '=']) || name.contains("--") || name.chars().any(char::is_control) {
        tr("Notifications")
    } else {
        name
    }
}

pub fn notes(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for n in &st.notes {
        let mut r = a.cut_top(ROW).inset(0.0, 2.0);
        // В том числе для UI Automation оставляем только имя приложения и время.
        let name = source(&n.app);
        let when = home::ago(st, n.at);
        let dismiss = r.cut_right(44.0).center(40.0, 40.0);
        if !n.aumid.is_empty() || n.link.is_some() {
            ui.spot(r, &format!("{} {name}, {when}", tr("Open")), 12.0, Act::NoteOpen(n.id));
        }
        r.cut_left(8.0);
        let picture = r.cut_left(34.0).center(32.0, 32.0);
        if ui.p.sees(picture) {
            let icon = if n.aumid.is_empty() { IconRef::Glyph(g::BELL) } else { IconRef::App(st.sender(n)) };
            ui.picture(&icon, picture);
        }
        r.cut_left(12.0);
        ui.right(&when, r.cut_right(90.0), 12.5, 400, c.dim);
        ui.text(name, r, 14.5, 600, c.text);
        ui.icon_button(dismiss, g::CLOSE, &format!("{} {name}", tr("Dismiss")), Act::NoteDismiss(n.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::{change, key, topics, Change};
    use std::time::{Duration, Instant};

    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None };
        State::new(Default::default(), look)
    }

    #[test]
    fn compact_clock_reserves_equal_icon_slots_and_gaps() {
        let mut st = state();
        for digits in [32.0, 62.0] {
            assert_eq!(compact_width(&st, |_, _, _| digits), 2.0 * (12.0 + 18.0 + 8.0) + digits);
        }
        st.cfg.general.top_auto_width = false;
        assert_eq!(compact_width(&st, |_, _, _| 32.0), 144.0);
    }

    #[test]
    fn codex_width_keeps_one_gap_between_label_and_stage() {
        let mut st = state();
        st.codex = Some(Status { stage: "думает".into(), remaining: "Неделя 59%".into(), ..Default::default() });
        for label in [38.0, 46.0] {
            let width = compact_width(&st, |text, _, _| match text {
                "Codex" => label, "думает" => 40.0, "Неделя 59%" => 68.0, _ => unreachable!(),
            });
            assert_eq!(width, 12.0 + 18.0 + 8.0 + label + 8.0 + 40.0 + 14.0 + 68.0 + 12.0);
        }
    }

    #[test]
    fn auto_width_fits_content_and_caps_long_track_titles() {
        let mut st = state();
        let width = |st: &State, w| compact_width(st, |_, _, _| w);
        st.cfg.general.top_pin = Some(Card::Media);
        st.track = Some(smooth_platform::media::Track {
            app: "Player".into(), title: "Test".into(), artist: String::new(), cover: None, playing: true,
            position: 0.0, duration: 60.0, at: Instant::now(), can_next: false, can_prev: false, can_seek: false, sources: 1,
        });
        assert!(width(&st, 54.0) < width(&st, 250.0));
        assert_eq!(width(&st, 500.0), width(&st, 3000.0));
        st.cfg.general.top_auto_width = false;
        assert_eq!(width(&st, 54.0), width(&st, 250.0));
    }

    #[test]
    fn compact_and_hover_follow_the_same_activity() {
        let mut st = state();
        assert_eq!(preferred(&st), Card::Time);
        st.track = Some(smooth_platform::media::Track {
            app: "Player".into(), title: "Test".into(), artist: String::new(), cover: None, playing: true,
            position: 0.0, duration: 60.0, at: Instant::now(), can_next: false, can_prev: false, can_seek: false, sources: 1,
        });
        assert_eq!(preferred(&st), Card::Media);
        st.timer = Some(Timer { total: 60, ends: Instant::now() + Duration::from_secs(60), paused: None, focus: false });
        st.codex = Some(Status { title: "Test".into(), stage: "думает".into(), started: 100, count: 1, ..Default::default() });
        assert_eq!(preferred(&st), Card::Media);
        assert_eq!(title(&st, None), "Медиа");
        assert_eq!(extra(&st), Extra::Timer);
        st.cfg.general.top_pin = Some(Card::Codex);
        assert_eq!(extra(&st), Extra::Player);
        st.cfg.general.top_secondary = false;
        assert_eq!(extra(&st), Extra::None);
        st.cfg.general.top_secondary = true;
        st.cfg.general.top_pin = None;
        st.codex.as_mut().unwrap().stage = "ждёт подтверждения".into();
        assert_eq!(extra(&st), Extra::Codex);
        st.codex.as_mut().unwrap().stage = "думает".into();
        for (card, _) in CARDS {
            st.cfg.general.top_pin = Some(card);
            assert_eq!(preferred(&st), card);
        }
        st.cfg.general.top_pin = None;
        assert_eq!(preferred(&st), Card::Media);
        st.track.as_mut().unwrap().playing = false;
        assert_eq!(preferred(&st), Card::Codex);
        st.codex = None;
        assert_eq!(preferred(&st), Card::Time);
        st.cfg.general.top_pin = Some(Card::Codex);
        assert!(!title(&st, None).contains("думает"));
    }

    #[test]
    fn layout_alert_is_independent_of_briefs_and_secondary() {
        let mut st = state();
        st.cfg.general.top_secondary = false;
        st.cfg.general.top_briefs = false;
        st.brief = Some(Brief::Layout);
        assert_eq!(extra(&st), Extra::Alert(Brief::Layout));
        st.cfg.general.layout_island = false;
        st.cfg.general.top_briefs = true;
        assert_eq!(extra(&st), Extra::None);
    }

    #[test]
    fn alerts_leave_pins_alone_and_do_not_cover_approval_or_repeat_a_completion() {
        let mut st = state();
        st.cfg.general.top_pin = Some(Card::Time);
        st.cfg.general.top_secondary = false;
        st.brief = Some(Brief::Timer);
        assert_eq!(extra(&st), Extra::Alert(Brief::Timer));
        assert_eq!(preferred(&st), Card::Time);
        st.cfg.general.top_briefs = false;
        assert_eq!(extra(&st), Extra::None);
        st.cfg.general.top_briefs = true;
        st.cfg.general.top_secondary = true;
        st.codex = Some(Status { stage: "ждёт подтверждения".into(), title: String::new(), started: 0, count: 1, ..Default::default() });
        assert_eq!(extra(&st), Extra::Codex);
        st.cfg.general.top_pin = Some(Card::Codex);
        st.brief = Some(Brief::Done);
        st.codex = Some(Status { stage: "завершил".into(), title: String::new(), started: 0, count: 0, ..Default::default() });
        assert_eq!(extra(&st), Extra::None);
    }

    #[test]
    fn shelf_is_temporary_and_separate_from_clipboard_history() {
        let mut st = state();
        st.shelf.add(vec![r"C:\demo\a.txt".into(), r"C:\demo\a.txt".into(), r"D:\b.png".into()]);
        assert_eq!(st.shelf.files.len(), 2);
        assert_eq!(extra(&st), Extra::Shelf);
        st.shelf.finish(false);
        assert_eq!(st.shelf.files.len(), 2);
        st.shelf.finish(true);
        assert_eq!(extra(&st), Extra::None);
        st.cfg.general.top_shelf = false;
        st.shelf.over = true;
        assert_eq!(extra(&st), Extra::None);
    }

    #[test]
    fn no_elapsed_time_for_absent_finished_or_future_start() {
        let mut status = Status { title: "Test".into(), stage: "выполняет".into(), started: 0, count: 2, ..Default::default() };
        assert!(elapsed(&status, 100).is_none());
        status.started = 105;
        assert!(elapsed(&status, 100).is_none());
        assert_eq!(elapsed(&status, 3828).as_deref(), Some("1:02:03"));
        status.count = 0;
        assert!(elapsed(&status, 3828).is_none());
    }

    #[test]
    fn notification_source_is_not_a_command_or_path() {
        assert_eq!(source("Mail"), "Mail");
        for unsafe_name in ["", "app --login", r"C:\programs\app.exe", "file:///test", "Mail\nbody", " --key"] {
            assert_eq!(source(unsafe_name), tr("Notifications"));
        }
    }

    #[test]
    fn a_status_disappears_from_accessibility_labels_too() {
        let mut st = state();
        st.codex = Some(Status { title: "Задача".into(), stage: "выполняет".into(), started: 0, count: 2, ..Default::default() });
        assert!(title(&st, Some(Card::Codex)).contains("Задача"));
        assert!(!title(&st, None).contains("Задача"));
        assert!(title(&st, None).contains("выполняет"));
        st.codex = None;
        assert!(!title(&st, Some(Card::Codex)).contains("Задача"));
        assert!(!title(&st, None).contains("Задача"));
    }

    #[test]
    fn switching_cards_crossfades_but_clock_ticks_stay_in_place() {
        let mut st = state();
        let current = What::Top(Some(Card::Codex));
        let open = key(&st, 0, &current);
        assert_eq!(change(&key(&st, 0, &What::Top(None)), &open), Change::Page);
        assert_eq!(change(&open, &key(&st, 0, &What::Top(Some(Card::Time)))), Change::Page);
        st.now += 1;
        assert_eq!(change(&open, &key(&st, 0, &current)), Change::InPlace);
        assert_ne!(topics(&current) & super::super::topic::CLOCK, 0);
        assert_eq!(topics(&current) & super::super::topic::MEDIA, 0);
    }
}
