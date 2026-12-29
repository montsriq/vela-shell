//! Alt+Tab: live pictures of every window, numbered, filtered by typing.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::rect;

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;

/// Columns and tile size for `n` windows on this screen.
fn grid(n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD);
    let tile = |cols: usize| (room.0 / cols as f32).min(330.0).min((room.1 / n.div_ceil(cols) as f32 - HEAD) * 1.6);
    // As big as possible while everything fits. Several ways to do that: rather wide than tall, and full rows.
    let most = (1..=n.min(9)).map(tile).fold(0.0, f32::max);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        let wide = cols as f32 * most / (rows as f32 * (most / 1.6 + HEAD));
        (wide / 2.2).ln().abs() + 0.3 * (cols * rows - n) as f32
    };
    let cols = (1..=n.min(9)).filter(|c| tile(*c) > most - 0.5).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
    (cols, most, most / 1.6 + HEAD)
}

// Как в PixelPerch, ведём непрерывную координату через границу кольца.
// Два окна меняются местами напрямую, чтобы не телепортировать соседа.
fn distance(i: usize, pos: f32, n: usize) -> f32 {
    let d = i as f32 - pos;
    if n < 3 { return d; }
    let period = n as f32;
    (d + period * 0.5).rem_euclid(period) - period * 0.5
}

impl State {
    pub fn filter_windows(&mut self, all: &[isize]) {
        let q = self.draft(Field::Filter).trim();
        let fits = |h: &isize| {
            let Some(w) = self.wins.iter().find(|w| w.hwnd == *h) else { return false };
            let app = self.owner.get(h).map(|o| self.app_name(o)).unwrap_or_default();
            q.is_empty() || smooth_core::search::score(q, &app).max(smooth_core::search::score(q, &w.title)).is_some()
        };
        let v: Vec<isize> = all.iter().filter(|h| fits(h)).copied().collect();
        self.switch = v;
        self.slide.set(0.0);
        self.selected = 0;
    }

    pub fn retain_windows(&mut self, keep: impl FnMut(&isize) -> bool) -> bool {
        let old = self.switch.len();
        let selected = self.switch.get(self.selected).copied();
        self.switch.retain(keep);
        if self.switch.len() == old { return false; }
        self.selected = self.switch.iter().position(|h| Some(*h) == selected)
            .unwrap_or_else(|| self.selected.min(self.switch.len().saturating_sub(1)));
        self.slide.set(self.selected as f32);
        true
    }

    pub fn step_window(&mut self, by: isize, motion: smooth_motion::Motion, visible: bool) {
        let n = self.switch.len();
        if n == 0 { return; }
        self.selected = (self.selected as isize + by).rem_euclid(n as isize) as usize;
        let target = if n < 3 { self.selected as f32 } else { self.slide.target() + by as f32 };
        if visible && self.cfg.general.carousel {
            self.slide.go(std::time::Instant::now(), target, motion.feedback());
        } else {
            self.slide.set(self.selected as f32);
        }
    }
}

fn extent(ctx: Ctx, n: usize) -> (f32, f32, f32) {
    let span = if n == 1 { 1.0 } else { 2.4 };
    let w = ((ctx.w * 0.94 - PAD * 2.0) / span).min(ctx.h * 0.84).min(540.0);
    (w, w / 1.6 + HEAD, span)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = st.switch.len();
    let filter = if st.draft(Field::Filter).is_empty() { 0.0 } else { 40.0 };
    if n == 0 {
        return (380.0, 130.0 + filter);
    }
    if st.cfg.general.carousel {
        let (w, h, span) = extent(ctx, n);
        return (w * span + PAD * 2.0, h + PAD * 2.0 + filter + 22.0);
    }
    let (cols, w, h) = grid(n, ctx);
    ((cols as f32 * w + 2.0 * PAD).max(260.0), n.div_ceil(cols) as f32 * h + 2.0 * PAD + filter)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if !st.draft(Field::Filter).is_empty() {
        let mut f = a.cut_top(34.0);
        a.cut_top(6.0);
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        return ui.empty(a, g::WINDOW, tr("No windows"), if st.draft(Field::Filter).is_empty() { "" } else { tr("Nothing matches") });
    }
    let n = st.switch.len();
    let carousel = st.cfg.general.carousel;
    let pos = st.slide.value(std::time::Instant::now());
    let (cols, w, h) = if carousel {
        ui.center(&format!("{} / {}", st.selected + 1, n), a.cut_bottom(22.0), 12.0, 600, c.dim);
        let (w, h, _) = extent(ui.ctx, n);
        (1, w, h)
    } else { grid(n, ui.ctx) };
    let left = a.cx() - cols as f32 * w / 2.0;
    for (i, hwnd) in st.switch.iter().enumerate() {
        let r = if carousel {
            let d = distance(i, pos, n);
            let scale = (1.0 - 0.36 * d.abs()).min(0.64 - 1.6 * (d.abs() - 1.0));
            if w * scale < 76.0 || h * scale < 56.0 { continue; }
            a.center(w * scale, h * scale).offset(w * 0.82 * d, 0.0)
        } else {
            rect(left + (i % cols) as f32 * w, a.y + (i / cols) as f32 * h, w, h)
        }.inset(4.0, 4.0);
        let Some(win) = st.wins.iter().find(|x| x.hwnd == *hwnd) else { continue };
        let id = st.owner.get(hwnd).cloned().unwrap_or_default();
        let on = i == st.selected;
        if on && carousel {
            ui.p.stroke(r, 16.0, 2.0, c.accent);
        } else if on {
            ui.out.ring = Some((r, 16.0));
        }
        let s = ui.spot(r, &win.title, 16.0, Act::Window(*hwnd));
        s.role = Role::Radio(on);
        s.glow = None;
        let mut t = rect(r.x + 8.0, r.y + 4.0, r.w - 16.0, HEAD - 8.0);
        ui.picture(&IconRef::App(id.clone()), t.cut_left(18.0).center(17.0, 17.0));
        t.cut_left(8.0);
        if i < 9 && r.w > 110.0 {
            ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, c.faint);
        }
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        let shot = rect(r.x + 8.0, r.y + HEAD, r.w - 16.0, r.h - HEAD - 8.0);
        ui.p.fill(shot, 11.0, c.card);
        if win.minimized {
            ui.picture(&IconRef::App(id), shot.center(48.0_f32.min(shot.h), 48.0_f32.min(shot.h)));
        } else {
            ui.out.thumbs.push((*hwnd, shot));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn any_number_of_windows_fits_the_screen() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1440.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            for n in 1..60 {
                let (cols, tw, th) = grid(n, ctx);
                assert!(cols as f32 * tw + 2.0 * PAD <= w && n.div_ceil(cols) as f32 * th + 2.0 * PAD <= h * 0.8, "{n} on {w}x{h}");
                assert!(tw > 40.0, "{n} on {w}x{h}: {tw}");
            }
        }
    }

    #[test]
    fn carousel_wraps_without_moving_the_target_backwards() {
        for n in 1..60 {
            for i in 0..n {
                assert_eq!(distance(i, i as f32, n), 0.0);
                if n >= 4 {
                    assert_eq!(distance(i, (i as f32 - 0.5).rem_euclid(n as f32), n), 0.5);
                }
            }
        }
    }

    #[test]
    fn repeated_keys_commit_immediately_even_when_motion_is_disabled() {
        let mut st = State::new(Default::default(), smooth_platform::util::system_look());
        st.cfg.general.carousel = true;
        st.switch = vec![10, 20, 30, 40, 50];
        let motion = smooth_motion::Motion { reduced: true, ..Default::default() };
        for step in [-1, -1, 1, 1, 1, -1] {
            st.step_window(step, motion, true);
            assert_eq!(distance(st.selected, st.slide.value(std::time::Instant::now()), 5), 0.0);
        }
        assert_eq!(st.selected, 0);
    }

    #[test]
    fn losing_a_window_preserves_the_filtered_selection() {
        let mut st = State::new(Default::default(), smooth_platform::util::system_look());
        st.switch = vec![10, 30, 40];
        st.selected = 1;
        assert!(st.retain_windows(|h| *h != 10));
        assert_eq!(st.switch[st.selected], 30);
        assert_eq!(st.slide.target(), 0.0);
        assert!(st.retain_windows(|h| *h != 30));
        assert_eq!(st.switch[st.selected], 40);
        assert!(st.retain_windows(|_| false));
        st.step_window(-1, Default::default(), true);
        assert_eq!(st.selected, 0);
    }

    #[test]
    fn filter_and_clear_restore_the_window_order() {
        let mut st = crate::render::demo(true, None, None);
        let all = st.switch.clone();
        let title = st.wins[1].title.clone();
        st.drafts.insert(Field::Filter, smooth_core::edit::TextBox::new(&title));
        st.filter_windows(&all);
        assert!(st.switch.contains(&st.wins[1].hwnd));
        st.drafts.insert(Field::Filter, smooth_core::edit::TextBox::new("zzzzzzzzzzzzz"));
        st.filter_windows(&all);
        assert!(st.switch.is_empty());
        st.drafts.remove(&Field::Filter);
        st.filter_windows(&all);
        assert_eq!(st.switch, all);
    }

    #[test]
    fn wide_rather_than_tall() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let cols = |n| grid(n, ctx).0;
        assert_eq!((cols(1), cols(2), cols(3), cols(4)), (1, 2, 3, 2));
        assert_eq!((cols(5), cols(6), cols(7), cols(8), cols(9)), (3, 3, 4, 4, 3));
    }
}
