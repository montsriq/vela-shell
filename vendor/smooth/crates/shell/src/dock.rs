use crate::state::*;
use smooth_core::config::Hide;
use smooth_platform::wins;

#[derive(Default)]
pub struct Wheel {
    target: String,
    rest: i32,
}
impl Wheel {
    pub fn turn(&mut self, target: &str, delta: i32, unit: i32) -> i32 {
        if self.target != target {
            target.clone_into(&mut self.target);
            self.rest = 0;
        }
        self.rest += delta;
        let steps = self.rest / unit;
        self.rest %= unit;
        steps
    }
}

impl State {
    pub fn dock_hide(&self, top: Option<isize>) -> Hide {
        let bar = &self.cfg.bar;
        if bar.per_app_hide {
            if let Some(hide) = top.and_then(|h| self.owner.get(&h)).and_then(|id| bar.hide_for.get(id)) {
                return if *hide { Hide::Always } else { Hide::Never };
            }
        }
        bar.hide
    }

    pub fn group_id(&self, id: &str) -> Option<u8> {
        self.cfg.bar.group.get(id).copied().filter(|n| (1..=3).contains(n))
    }
    pub fn groups_on(&self, monitor: isize) -> Vec<u8> {
        let b = &self.cfg.bar;
        if !b.groups || b.group.is_empty() || monitor != self.main && b.all_screens && b.apps_on != smooth_core::config::AppsOn::Everywhere {
            return vec![];
        }
        (1..=3).filter(|n| self.tasks.iter().any(|t| t.pinned && self.group_id(&t.id) == Some(*n))).collect()
    }
    pub fn next_display(&self, id: &str, monitor: isize) -> Option<(isize,i32,i32)> {
        let windows = self.windows_on(id, monitor);
        let win = windows.iter().find(|w| w.monitor == monitor).or_else(|| windows.first())?;
        let displays = &self.displays;
        let index = displays.iter().position(|m| m.id == win.monitor)?;
        let m = &displays[(index + 1) % displays.len()];
        (m.id != win.monitor).then_some((win.hwnd, m.x + m.w / 2, m.y + m.h / 2))
    }
    pub fn transfer_window(&self, id: &str, monitor: isize) -> Option<(isize, wins::Landing)> {
        let (h,x,y) = self.next_display(id, monitor)?;
        Some((h, wins::landing(h,x,y)?))
    }
}

// shortcut: читаем только явный прогресс в заголовке, без внедрения в Explorer.
pub fn progress(title: &str) -> Option<(u8, bool)> {
    let (left, _) = title.split_once('%')?;
    let text = title.to_lowercase();
    let download = ["download", "загрузк", "скачив", "pobier"].iter().any(|k| text.contains(k));
    if !download && !["copying", "moving", "extracting", "installing", "complete", "копиров", "перемещ", "выполнено", "распаков", "установк", "kopiow"].iter().any(|k| text.contains(k)) {
        return None;
    }
    let left = left.trim_end();
    let before = left.trim_end_matches(|c: char| c.is_ascii_digit());
    if before.ends_with(['.', ',', '-']) { return None; }
    let n: u8 = left[before.len()..].parse().ok()?;
    (n < 100).then_some((n, download))
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_platform::util::SystemLook;
    fn state() -> State {
        State::new(Default::default(), SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None })
    }

    #[test]
    fn progress_ignores_battery_discounts_and_completed_jobs() {
        assert_eq!(progress("Загрузка файла — 41%"), Some((41, true)));
        assert_eq!(progress("Copying 6% complete"), Some((6, false)));
        for t in ["100% complete", "12% скидка", "Battery 32%", "Download 101%", "Загрузка 4.5%"] {
            assert_eq!(progress(t), None, "{t}");
        }
    }

    #[test]
    fn separate_monitors_and_grouped_pins() {
        let mut st = state();
        let b = &mut st.cfg.bar;
        b.groups = true;
        b.group.insert("a".into(), 1);
        b.group.insert("b".into(), 1);
        b.per_app_hide = true;
        b.hide_for.insert("b".into(), true);
        st.owner.insert(2, "b".into());
        st.tasks = smooth_core::tasks::arrange(&mut vec![], &["a".into(),"b".into()], &[(2,"b".into())], &[]);
        assert_eq!(st.tasks_on(0)[0].id, "b");
        assert_eq!(st.dock_hide(Some(2)), Hide::Always);
        assert_eq!(st.dock_hide(Some(3)), Hide::Never);
        st.cfg.bar.per_app_hide = false;
        st.cfg.bar.groups = false;
        assert_eq!(st.dock_hide(Some(2)), Hide::Never);
        assert_eq!(st.tasks_on(0).len(), 2);
    }

    #[test]
    fn move_uses_nearby_window_and_volume_stays_on_its_screen() {
        let mut st = state();
        for (hwnd, monitor, x) in [(1, 21, -1920), (2, 22, 0)] {
            st.displays.push(smooth_platform::util::Monitor { id: monitor, x, y:0, w:1920, h:1080, scale:1.0, name:"test".into(), primary:x==0 });
            st.wins.push(wins::Win { hwnd, monitor, exe:"demo.exe".into(), title:"test".into(), aumid:"demo".into(), pid:1, minimized:false });
            st.owner.insert(hwnd, "demo".into());
        }
        assert_eq!(st.next_display("demo",22), Some((2,-960,540)));
        assert_eq!(st.next_display("demo",21), Some((1,960,540)));
        st.displays.pop();
        assert_eq!(st.next_display("demo",21), None);
        let now = std::time::Instant::now();
        st.app_volume = Some(("demo".into(),21,0.2));
        st.volume_until = Some(now + std::time::Duration::from_secs(1));
        assert!(st.volume_here(21,now));
        assert!(!st.volume_here(22,now));
    }

    #[test]
    fn wheel_independent_between_targets() {
        let mut w = Wheel::default();
        assert_eq!(w.turn("music", 70, 120), 0);
        assert_eq!(w.turn("video", 60, 120), 0);
        assert_eq!(w.turn("video", 60, 120), 1);
        assert_eq!(w.turn("music", -240, 120), -2);
    }
}
