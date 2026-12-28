//! Только всплывающие карточки. Историей управляет центр уведомлений.
use crate::state::{Act, State, To, Toast};
use crate::ui::*;
use smooth_core::config::{Corner, Destination};
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_platform::notify::Note;
use std::rc::Rc;
use std::time::Instant;

pub fn screen(screens: &[smooth_platform::util::Monitor], name: &str, covered: &[isize]) -> Option<isize> {
    screens.iter().filter(|m| !covered.contains(&m.id))
        .min_by_key(|m| (m.name != name, !m.primary)).map(|m| m.id)
}

pub fn anchor(corner: Corner) -> (f32, f32) {
    match corner {
        Corner::TopLeft => (0.0, 0.0),
        Corner::TopRight => (1.0, 0.0),
        Corner::BottomLeft => (0.0, 1.0),
        Corner::BottomRight => (1.0, 1.0),
    }
}

pub fn bounds(corner: Corner, (w, h): (f32, f32), size: (f32, f32), bottom: bool, bar: f32) -> smooth_core::Rect {
    let (x, y) = anchor(corner);
    let margin = 16.0 + if bottom == (y == 1.0) { bar } else { 0.0 };
    let left = if x == 0.0 { 12.0 } else { w - size.0 - 12.0 };
    let top = if y == 0.0 { margin } else { h - size.1 - margin };
    rect(left.max(0.0), top.clamp(0.0, (h - size.1).max(0.0)), size.0, size.1)
}

pub fn corner(selected: bool, fullscreen: bool, destination: Destination) -> bool {
    selected && !fullscreen && destination == Destination::Corner
}

pub fn push(items: &mut Vec<Rc<Toast>>, note: Note, until: Instant, destination: Destination) {
    items.retain(|t| note.id == 0 || note.id != t.note.id);
    items.insert(0, Rc::new(Toast { note, until, to: To::Sender }));
    items.truncate(if destination == Destination::Corner { 3 } else { 1 });
}

pub fn line(text: &str) -> String {
    let mut s = String::new();
    let mut gap = false;
    for (i, ch) in text.chars().enumerate() {
        if i >= 120 { s.push('…'); break; }
        if ch.is_whitespace() || ch.is_control() {
            gap = !s.is_empty();
        } else {
            if gap { s.push(' '); }
            gap = false;
            s.push(ch);
        }
    }
    s
}

const ROW: f32 = 50.0;
const AVATAR: f32 = 44.0;
const CLOSE: f32 = 32.0;

pub fn lines(n: &Note) -> (String, String) {
    let mut title = line(&n.title);
    let mut body = line(&n.body);
    if title.is_empty() { title = line(&n.app); }
    if body.is_empty() || body == title {
        body = line(&n.app);
        if body == title { body.clear(); }
    }
    (title, body)
}

fn dimensions(text: f32, count: usize, screen: f32) -> (f32, f32) {
    let width = (text.ceil() + AVATAR + CLOSE + 14.0).clamp(224.0, 312.0);
    (width.min((screen - 24.0).max(1.0)), ROW * count as f32 + 6.0)
}

pub fn size(st: &State, sh: &smooth_compose::painter::Shared, ctx: Ctx) -> (f32, f32) {
    let widest = st.banners.iter().map(|item| {
        let (title, body) = lines(&item.note);
        sh.measure(&title, 13.0, 600, None).0.max(sh.measure(&body, 12.5, 400, None).0)
    }).fold(0.0, f32::max);
    dimensions(widest, st.banners.len(), ctx.w)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut area = ui.p.area().inset(4.0, 3.0);
    for (i, item) in st.banners.iter().enumerate() {
        let n = &item.note;
        let mut r = area.cut_top(ROW);
        if i > 0 { ui.p.fill(rect(r.x + AVATAR, r.y, r.w - AVATAR - 12.0, 1.0), 0.0, c.line); }
        let (title, body) = lines(n);
        let action = |open| Act::Banner { item: item.clone(), open };
        let close = r.cut_right(CLOSE).center(28.0, 28.0);
        ui.spot(r, &format!("{title}. {body}"), 14.0, action(true)).detail = n.app.clone();
        ui.icon_button(close, g::CLOSE, tr("Dismiss"), action(false));
        let icon = r.cut_left(AVATAR);
        if item.to == To::Update {
            super::welcome::mark(ui, icon.center(26.0, 26.0));
        } else {
            ui.sender(n, icon.center(30.0, 30.0));
        }
        r.cut_right(4.0);
        ui.text(&title, rect(r.x, r.y + if body.is_empty() { 15.0 } else { 6.0 }, r.w, 19.0), 13.0, 600, c.text);
        ui.text(&body, rect(r.x, r.y + 25.0, r.w, 18.0), 12.5, 400, c.dim);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_is_exclusive_and_respects_the_old_pill_switch() {
        let mut a = smooth_core::config::Alerts::default();
        assert_eq!(a.destination(), Destination::Windows);
        a.in_pill = true;
        assert_eq!(a.destination(), Destination::Pill);
        a.placement = Some(Destination::Corner);
        assert_eq!(a.destination(), Destination::Corner);
        assert!(corner(true, false, a.destination()));
        assert!(!corner(false, false, a.destination()));
        assert!(!corner(true, true, a.destination()));
        assert!(!corner(true, false, Destination::Island));
    }

    #[test]
    fn one_free_monitor_and_no_video_overlay() {
        let display = |id, name: &str| smooth_platform::util::Monitor {
            id, name: name.into(), primary: id == 2, x: 0, y: 0, w: 1920, h: 1080, scale: 1.0,
        };
        let screens = [display(1, "left"), display(2, "right")];
        assert_eq!(screen(&screens, "", &[]), Some(2));
        assert_eq!(screen(&screens, "left", &[]), Some(1));
        assert_eq!(screen(&screens, "left", &[1]), Some(2));
        assert_eq!(screen(&screens, "gone", &[]), Some(2));
        assert_eq!(screen(&screens, "", &[2]), Some(1));
        assert_eq!(screen(&screens, "right", &[1, 2]), None);
    }

    #[test]
    fn four_corners_avoid_the_bar_only_on_its_edge() {
        use smooth_core::config::Corner::*;
        let pos = |corner, bottom| {
            let r = bounds(corner, (800.0, 600.0), (300.0, 80.0), bottom, 50.0);
            (r.x, r.y)
        };
        assert_eq!(pos(TopLeft, true), (12.0, 16.0));
        assert_eq!(pos(TopRight, false), (488.0, 66.0));
        assert_eq!(pos(BottomLeft, false), (12.0, 504.0));
        assert_eq!(pos(BottomRight, true), (488.0, 454.0));
        assert_eq!(smooth_core::config::Alerts::default().corner, BottomRight);
    }

    #[test]
    fn short_alerts_shrink_and_long_ones_fit_the_display() {
        assert_eq!(dimensions(116.0, 1, 1920.0), (224.0, 56.0));
        assert_eq!(dimensions(175.0, 1, 1920.0), (265.0, 56.0));
        assert_eq!(dimensions(900.0, 3, 1920.0), (312.0, 156.0));
        assert_eq!(dimensions(900.0, 1, 300.0), (276.0, 56.0));
    }

    #[test]
    fn empty_payload_does_not_repeat_the_title() {
        let mut n = Note { id: 1, app: "Mail".into(), aumid: "Mail".into(), title: "   ".into(), body: String::new(), at: 0, face: None, link: None };
        assert_eq!(lines(&n), ("Mail".into(), String::new()));
        n.title = "Letter".into();
        assert_eq!(lines(&n), ("Letter".into(), "Mail".into()));
        n.body = "Letter".into();
        assert_eq!(lines(&n), ("Letter".into(), "Mail".into()));
    }

    #[test]
    fn messages_are_short_single_lines() {
        assert_eq!(line("   Привет\r\n мир  "), "Привет мир");
        assert!(line(&"😃".repeat(900)).chars().count() <= 121);
    }

    #[test]
    fn bounded_stack_replaces_updates_and_expires_each_card() {
        let now = Instant::now();
        let mut items = vec![];
        for id in [1, 2, 3, 4, 2] {
            let note = Note { id, app: "App".into(), aumid: "App".into(), title: id.to_string(), body: String::new(), at: 0, face: None, link: None };
            push(&mut items, note, now + std::time::Duration::from_secs(id as u64), Destination::Corner);
        }
        assert_eq!(items.iter().map(|n| n.note.id).collect::<Vec<_>>(), [2, 4, 3]);
        items.retain(|n| n.until > now + std::time::Duration::from_secs(3));
        assert_eq!(items.len(), 1);
        let note = items[0].note.clone();
        push(&mut items, note, now, Destination::Island);
        assert_eq!(items.len(), 1);
    }
}
