//! Верхний остров не участвует в раскладке и автоскрытии панели задач.
use super::*;

/// При отключении дисплея выбираем доступный экран, не меняя сохранённый выбор.
pub fn top_monitor(choice: &str, screens: &[Monitor]) -> Option<isize> {
    let left = || screens.iter().min_by_key(|m| (m.x, !m.primary, m.y));
    let monitor = match choice.trim() {
        "off" => return None,
        "primary" => screens.iter().find(|m| m.primary),
        "right" => screens.iter().max_by_key(|m| (m.x + m.w, m.primary)),
        "left" => left(),
        name => screens.iter().find(|m| m.name.eq_ignore_ascii_case(name)),
    };
    monitor.or_else(left).map(|m| m.id)
}

pub(crate) fn follow(pending: &mut Option<isize>, candidate: Option<isize>) -> Option<isize> {
    let previous = std::mem::replace(pending, candidate);
    candidate.filter(|id| previous == Some(*id))
}

pub(super) fn visible(here: bool, full: bool, maximized: bool, hide_maximized: bool, pinned: bool) -> bool {
    here && (pinned || !full && !(maximized && hide_maximized))
}

fn inset(bar: f32, adaptive: bool, busy: bool) -> f32 {
    if adaptive && busy { bar.max(40.0) } else { bar }
}

pub(crate) fn bounds(ctx: Ctx, size: (f32, f32), inset: f32) -> Rect {
    let y = inset + layout::MARGIN;
    let w = size.0.min((ctx.w - layout::MARGIN * 2.0).max(1.0));
    let h = size.1.min((ctx.h - y - layout::MARGIN).max(1.0));
    rect(((ctx.w - w) / 2.0).round(), y, w, h)
}

impl State {
    /// Часы обновляет штатный минутный тик, таймер сам назначает следующий.
    pub(crate) fn top_needs_seconds(&self) -> bool {
        if self.cfg.general.top_mic && self.mic_since.is_some() && self.top_card.is_some() { return true; }
        match self.top_card {
            Some(Card::Codex) => self.codex.as_ref().is_some_and(|s| s.started > 0 && s.count > 0),
            Some(Card::Media) => self.track.as_ref().is_some_and(|t| t.playing),
            _ => false,
        }
    }
}

impl Overlay {
    pub(crate) fn shows_top(&self) -> bool {
        self.top_here && !self.top_hidden
    }

    pub(super) fn refresh_top(&mut self, st: &State, motion: Motion, dirty: u32) -> Result<()> {
        if !self.shows_top() {
            if let Some(s) = &self.top {
                self.bars.Children()?.Remove(&s.glass.root)?;
                self.top = None;
            }
            return Ok(());
        }
        let chat = crate::dot::active();
        let what = if !chat && !self.kept_off && !st.banners.is_empty() && st.top_card.is_none() && st.cfg.alerts.destination() == smooth_core::config::Destination::Island {
            What::Banners
        } else {
            What::Top(st.top_card)
        };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let bar = match st.cfg.bar.edge {
            Edge::Top => views::bar::pill_height(st, self.m.id) + layout::GAP,
            Edge::Bottom => 0.0,
        };
        let offset = inset(bar, st.cfg.general.top_adaptive, self.top_busy);
        let r = if chat {
            let anchor = self.top.as_ref().map_or(offset, |s| s.rect.y - layout::MARGIN);
            bounds(self.ctx, crate::dot::SIZE, anchor)
        } else {
            bounds(self.ctx, views::size(st, &self.gfx.shared, self.ctx, &what), offset)
        };
        if let Some(s) = &mut self.top {
            if s.what == what && s.rect == r && dirty & views::topics(&what) == 0 {
                return Ok(());
            }
            let spring = if r.h > s.rect.h { motion.panel() } else { motion.retreat() };
            s.update(&cx, &what, r, dirty, spring)?;
        } else {
            let size = (self.m.w as f32, self.m.h as f32);
            let s = Surface::new(&cx, &self.style, size, &what, r, (0.5, 0.0))?;
            // Открытые снизу и сверху панели должны оставаться над островом.
            s.glass.show()?;
            self.bars.Children()?.InsertAtBottom(&s.glass.root)?;
            self.top = Some(s);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(id: isize, x: i32, primary: bool, scale: f32) -> Monitor {
        Monitor { id, name: format!("DISPLAY{id}"), x, y: 0, w: 1920, h: 1080, primary, scale }
    }

    #[test]
    fn following_waits_for_stable_cursor_and_resets_when_blocked() {
        let mut pending = None;
        for id in [Some(1), Some(2), None, Some(2)] {
            assert_eq!(follow(&mut pending, id), None);
        }
        assert_eq!(follow(&mut pending, Some(2)), Some(2));
    }

    #[test]
    fn island_visibility_respects_the_selected_screen_and_mode() {
        for hide in [true, false] {
            assert!(!visible(false, false, false, hide, true));
            assert!(visible(true, false, false, hide, false));
            assert!(!visible(true, true, false, hide, false));
            assert!(!visible(true, true, true, hide, false));
            assert!(visible(true, true, true, hide, true));
            assert_eq!(visible(true, false, true, hide, false), !hide);
        }
    }

    #[test]
    fn monitor_order_and_dpi_do_not_decide_which_screen_is_left() {
        let all = [monitor(1, 0, true, 1.5), monitor(2, 1920, false, 1.0), monitor(3, -1920, false, 1.25)];
        assert_eq!(top_monitor("left", &all), Some(3));
        assert_eq!(top_monitor("primary", &all), Some(1));
        assert_eq!(top_monitor("right", &all), Some(2));
        assert_eq!(top_monitor("display2", &all), Some(2));
        assert_eq!(top_monitor("off", &all), None);
    }

    #[test]
    fn missing_display_falls_back_and_returns_on_reconnect() {
        let all = [monitor(1, 0, true, 1.0), monitor(2, -1920, false, 2.0)];
        assert_eq!(top_monitor("left", &[]), None);
        assert_eq!(top_monitor("left", &all[..1]), Some(1));
        assert_eq!(top_monitor("DISPLAY2", &all[..1]), Some(1));
        assert_eq!(top_monitor("DISPLAY2", &all), Some(2));
        assert_eq!(top_monitor("primary", &all[1..]), Some(2));
    }

    #[test]
    fn only_a_visible_running_duration_needs_an_extra_tick() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None };
        let mut st = State::new(Default::default(), look);
        st.codex = Some(crate::codex::Status { title: "Test".into(), stage: "думает".into(), started: 100, count: 1, ..Default::default() });
        assert!(!st.top_needs_seconds());
        st.top_card = Some(Card::Codex);
        assert!(st.top_needs_seconds());
        st.codex.as_mut().unwrap().count = 0;
        assert!(!st.top_needs_seconds());
        for card in [Card::Time, Card::Media, Card::Notifications] {
            st.top_card = Some(card);
            assert!(!st.top_needs_seconds());
        }
    }

    #[test]
    fn tab_clearance_is_scaled_once_and_does_not_stack_with_a_top_bar() {
        assert_eq!(inset(0.0, true, true), 40.0);
        assert_eq!(inset(56.0, true, true), 56.0);
        assert_eq!(inset(0.0, false, true), 0.0);
        assert_eq!(inset(0.0, true, false), 0.0);
    }

    #[test]
    fn expansion_keeps_its_anchor_and_avoids_the_top_bar() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let ctx = Ctx { apps: 0, monitor: 1, w: 1920.0 / scale, h: 1080.0 / scale };
            let small = bounds(ctx, (168.0, 36.0), 0.0);
            let open = bounds(ctx, (368.0, 194.0), 0.0);
            assert_eq!(small.cx(), open.cx());
            assert_eq!(small.y, open.y);
            assert_eq!(open.cx() * scale, 960.0);
            let below = bounds(ctx, (368.0, 194.0), layout::STRIP);
            assert!(below.y >= layout::STRIP);
            let wide = bounds(ctx, (3000.0, 1800.0), layout::STRIP);
            assert!(wide.x >= layout::MARGIN && wide.right() <= ctx.w);
            assert!(wide.y >= layout::STRIP && wide.bottom() <= ctx.h);
        }
    }
}
