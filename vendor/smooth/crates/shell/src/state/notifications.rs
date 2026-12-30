use super::*;

impl State {
    pub(super) fn has_alert_rule(&self, rules: &[String], n: &os::notify::Note) -> bool {
        if rules.is_empty() { return false; }
        let id = self.sender(n);
        rules.iter().any(|key| key == &n.aumid || key == &id || self.notification_source(key, "") == id)
    }

    // При смене режима окна переносим карточку один раз, не продлевая показ.
    pub fn route_previews(&mut self, island: bool) -> bool {
        if self.notice_display.is_none() {
            let changed = self.toast.is_some() || !self.banners.is_empty() || self.code.is_some();
            self.toast = None;
            self.banners.clear();
            self.code = None;
            return changed;
        }
        if !island && self.cfg.alerts.destination() == smooth_core::config::Destination::Island && !self.banners.is_empty() {
            let item = self.banners.remove(0);
            self.banners.clear();
            if self.toast.is_none() && item.until > Instant::now() { self.toast = Some(Rc::unwrap_or_clone(item)); }
            return true;
        }
        false
    }

    // Не сдвигаем строки под курсором и сохраняем адрес карточки до отпускания кнопки.
    pub fn expire_previews(&mut self, now: Instant, over_stack: bool, over_pill: bool) -> bool {
        if !over_stack { self.banners.retain(|t| t.until > now); }
        if let Some(t) = self.toast.as_mut().filter(|t| t.until <= now) {
            if over_pill { t.until = now + Duration::from_secs(1); } else { self.toast = None; }
        }
        over_stack && self.banners.iter().any(|t| t.until <= now)
    }

    // У собственных подсказок Vela и сообщений из трея нет записи в центре Windows.
    pub(crate) fn reconcile_previews(&mut self) {
        let current = |id, source: &str| id == 0 || self.notes.iter().any(|n| n.id == id && n.aumid == source);
        let live = |t: &Toast| current(t.note.id, &t.note.aumid);
        self.banners.retain(|t| live(t));
        if self.toast.as_ref().is_some_and(|t| !live(t)) { self.toast = None; }
        if self.code.as_ref().is_some_and(|c| !current(c.id, &c.source)) { self.code = None; }
    }

    pub fn quiet(&self) -> bool {
        (self.cfg.alerts.hide_in_presentation && self.presenting) || self.cfg.alerts.do_not_disturb || self.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }

    pub fn can_interrupt(&self, n: &os::notify::Note) -> bool {
        !self.quiet() && self.notice_display.is_some() && self.card_allowed(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None })
    }

    fn message(id: u32) -> os::notify::Note {
        os::notify::Note { id, app: "Mail".into(), aumid: "Mail".into(), title: "Test".into(), body: "Hello".into(), at: 1, face: None, link: None }
    }

    fn toast(id: u32) -> Toast {
        Toast { note: message(id), until: Instant::now() + Duration::from_secs(6), to: To::Sender }
    }

    #[test]
    fn stale_snapshot_does_not_restore_dismissed_notes() {
        let mut st = state();
        st.replace_windows_notes(vec![message(1), message(2)]);
        st.dismiss_notes(&[1]);
        st.replace_windows_notes(vec![message(1), message(2)]);
        assert_eq!(st.notes.len(), 1);
        assert_eq!(st.notes[0].id, 2);
        let mut next = message(1);
        next.at += 1;
        st.replace_windows_notes(vec![next]);
        assert_eq!(st.notes.len(), 1);
        st.dismiss_notes(&[1]);
        st.replace_windows_notes(vec![]);
        st.replace_windows_notes(vec![message(1)]);
        assert_eq!(st.notes.len(), 1);
    }

    #[test]
    fn pause_keeps_badge_and_presentation_hides_contents() {
        let mut st = state();
        let n = message(7);
        st.notice_display = Some(1);
        let id = st.sender(&n);
        st.paused_apps.insert(id.clone(), os::util::now() + 900);
        st.replace_windows_notes(vec![n.clone()]);
        st.refresh_badges();
        assert_eq!(st.badges.get(&id), Some(&vec![7]));
        assert!(!st.can_interrupt(&n));
        st.paused_apps.insert(id, 1);
        assert!(st.can_interrupt(&n));
        st.presenting = true;
        assert!(!st.can_interrupt(&n));
        assert!(st.preview_note(&n).title.is_empty());
        st.cfg.alerts.hide_in_presentation = false;
        assert!(st.can_interrupt(&n));
        assert_eq!(st.preview_note(&n).title, n.title);
    }

    #[test]
    fn profile_rules_follow_the_group_shown_in_settings() {
        let mut st = state();
        let mut n = message(3);
        n.aumid = "Mail.work".into();
        st.apps.push(os::apps::App { id: "Mail".into(), name: "Mail".into(), ..Default::default() });
        st.cfg.alerts.no_badge.push("Mail.work".into());
        st.cfg.alerts.muted.push("Mail.work".into());
        st.cfg.alerts.private.push("Mail.work".into());
        st.replace_windows_notes(vec![n, message(4)]);
        st.refresh_badges();
        assert!(st.badges.is_empty());
        assert!(!st.card_allowed(&st.notes[1]));
        assert!(st.private_note(&st.notes[1]));
    }

    #[test]
    fn island_handoff_has_one_copy_and_keeps_the_deadline() {
        let mut st = state();
        st.notice_display = Some(2);
        st.cfg.alerts.placement = Some(smooth_core::config::Destination::Island);
        let item = Rc::new(toast(1));
        st.banners.push(item.clone());
        assert!(st.route_previews(false));
        assert!(st.banners.is_empty());
        assert_eq!(st.toast.as_ref().unwrap().until, item.until);
        assert!(!st.route_previews(true));
        st.notice_display = None;
        assert!(st.route_previews(false));
        assert!(st.toast.is_none());
    }

    #[test]
    fn hovering_keeps_the_stack_stable_only_until_pointer_leaves() {
        let mut st = state();
        let end = Instant::now() + Duration::from_secs(8);
        let first = Rc::new(toast(1));
        st.banners.push(first.clone());
        st.toast = Some(toast(2));
        assert!(st.expire_previews(end, true, false));
        assert!(Rc::ptr_eq(&st.banners[0], &first));
        assert!(st.toast.is_none());
        assert!(!st.expire_previews(end, false, false));
        assert!(st.banners.is_empty());
    }

    #[test]
    fn quiet_and_fullscreen_keep_history_without_codes_or_cards() {
        let mut st = state();
        let n = message(5);
        st.replace_windows_notes(vec![n.clone()]);
        assert!(!st.can_interrupt(&n));
        st.notice_display = Some(2);
        assert!(st.can_interrupt(&n));
        st.cfg.alerts.do_not_disturb = true;
        assert!(!st.can_interrupt(&n));
        st.cfg.alerts.do_not_disturb = false;
        st.timer = Some(Timer { total: 60, ends: Instant::now() + Duration::from_secs(60), paused: None, focus: true });
        assert!(!st.can_interrupt(&n));
        assert_eq!(st.unread(), 1);
    }

    #[test]
    fn code_follows_only_its_source() {
        let mut st = state();
        st.replace_windows_notes(vec![message(1), message(2)]);
        st.code = Some(Code { id: 2, source: "Mail".into(), digits: "1234".into(), from: "Mail".into(), copied: false, until: Instant::now() });
        st.dismiss_notes(&[1]);
        assert!(st.code.is_some());
        st.replace_windows_notes(vec![]);
        assert!(st.code.is_none());
    }

    #[test]
    fn windows_removal_clears_the_pill_and_corner_but_keeps_local_messages() {
        let mut st = state();
        st.replace_windows_notes(vec![message(1), message(2)]);
        let local = st.add_max_note("MAX".into(), "Test".into());
        st.toast = Some(toast(1));
        st.banners = vec![Rc::new(toast(1)), Rc::new(toast(2)), Rc::new(crate::updates::notice(6))];
        st.replace_windows_notes(vec![message(2)]);
        st.refresh_badges();
        assert!(st.toast.is_none());
        assert_eq!(st.banners.len(), 2);
        assert_eq!(st.banners[0].note.id, 2);
        assert_eq!(st.banners[1].to, To::Update);
        assert_eq!(st.badges["Mail"], [2]);
        assert_eq!(st.badges[MAX_LOCAL], [local.id]);
    }

    #[test]
    fn recycled_id_does_not_keep_another_apps_popup() {
        let mut st = state();
        st.toast = Some(toast(1));
        let mut replaced = message(1);
        replaced.aumid = "Work".into();
        st.replace_windows_notes(vec![replaced]);
        assert!(st.toast.is_none());
        st.toast = Some(crate::updates::notice(6));
        st.replace_windows_notes(vec![]);
        assert_eq!(st.toast.unwrap().to, To::Update);
    }

    #[test]
    fn max_limit_retires_the_oldest_preview_too() {
        let mut st = state();
        let old = st.add_max_note("MAX".into(), "Test".into());
        st.toast = Some(Toast { note: old, ..toast(1) });
        for _ in 0..20 { st.add_max_note("MAX".into(), "Test".into()); }
        assert_eq!(st.unread(), 20);
        assert!(st.toast.is_none());
    }
}
