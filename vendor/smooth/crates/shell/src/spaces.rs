//! Расстановка по явной команде. Дальше реагируем только на появление окон.
use crate::app::{App, Tick};
use crate::state::{Field, State};
use crate::views::topic;
use smooth_core::spaces::Layout;
use smooth_core::i18n::tr;
use smooth_platform::{apps, util, wins};
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Session {
    pub active: String,
    assigned: HashMap<usize, (isize, u32)>,
    pending: HashMap<String, Instant>,
}

fn key(st: &State, w: &wins::Win) -> String {
    let id = st.owner.get(&w.hwnd).map(String::as_str).unwrap_or_default();
    if !id.is_empty() && !id.contains([':', '/', '\\']) { return id.into(); }
    w.exe.rsplit(['/', '\\']).next().unwrap_or_default().to_lowercase()
}

impl Session {
    fn assign(&mut self, st: &State, layout: &Layout, start: bool) -> Vec<(usize, usize)> {
        self.assigned.retain(|_, &mut id| st.wins.iter().any(|w| (w.hwnd, w.pid) == id));
        let mut moves = vec![];
        for (i,w) in st.wins.iter().enumerate() {
            let id = (w.hwnd, w.pid);
            if self.assigned.values().any(|v| *v == id) { continue; }
            let app = key(st,w);
            if let Some((j,slot)) = layout.slots.iter().enumerate().find(|(j,s)| {
                (start || st.cfg.spaces.follow || self.pending.contains_key(&s.app))
                    && !self.assigned.contains_key(j) && (s.app == app || s.app.eq_ignore_ascii_case(w.exe.rsplit('\\').next().unwrap_or_default()))
            }) {
                self.pending.remove(&slot.app);
                self.assigned.insert(j,id);
                moves.push((j,i));
            }
        }
        moves
    }

    fn missing(&mut self, st: &State, layout: &Layout, now: Instant) -> Vec<String> {
        self.pending.retain(|_,until| *until > now);
        let mut launch = vec![];
        if st.cfg.spaces.launch {
            for s in &layout.slots {
                // Не запускаем путь из профиля. Разрешены только местные элементы каталога Windows.
                if self.pending.contains_key(&s.app) || st.app(&s.app).is_none() || s.app.contains([':', '/', '\\'])
                    || self.assigned.keys().any(|j| layout.slots[*j].app == s.app) { continue; }
                self.pending.insert(s.app.clone(), now + Duration::from_secs(30));
                launch.push(s.app.clone());
            }
        }
        launch
    }
}

impl App {
    pub fn save_space(&mut self, replace: Option<String>) {
        if self.run.hands_off || self.st.cfg.spaces.disabled { return; }
        let name = replace.as_deref().unwrap_or_else(|| self.st.draft(Field::Space)).trim().to_owned();
        let n = self.st.space_displays.len();
        let spaces = &self.st.cfg.spaces;
        if name.is_empty() || name.chars().count() > 32 || name.chars().any(char::is_control) {
            return self.say(tr("Use a name of 1–32 characters"), "");
        }
        if spaces.find(&name,n).is_some() && replace.is_none() {
            return self.say(tr("This layout already exists"), tr("Use the menu next to its name"));
        }
        if spaces.layouts.len() >= 32 && spaces.find(&name,n).is_none() {
            return self.say(tr("Layout limit reached"), "32");
        }
        self.session.active.clear();
        self.windows();
        let slots: Vec<_> = self.st.wins.iter().filter_map(|w| {
            let i = self.st.space_displays.iter().position(|m| *m == w.monitor)?;
            wins::spaces::capture(w, key(&self.st,w), i)
        }).collect();
        if slots.is_empty() || slots.len() > 64 || n > 16 {
            return self.say(tr("Cannot save this layout"), tr("Keep 1–64 ordinary windows visible"));
        }
        self.set(|c| c.spaces.put(name,n,slots));
        self.st.drafts.remove(&Field::Space);
        self.set_field(None);
        self.dirty |= topic::EDIT;
    }

    pub fn apply_space(&mut self, name: String) {
        if self.run.hands_off || self.st.cfg.spaces.disabled || self.st.cfg.spaces.find(&name,self.st.space_displays.len()).is_none() { return; }
        self.close(false);
        self.session.active.clear();
        self.windows();
        self.session.active = name;
        self.session.assigned.clear();
        self.arrange_space(true);
    }

    pub fn arrange_space(&mut self, start: bool) {
        if self.run.hands_off || self.session.active.is_empty() { return; }
        let st = &self.st;
        let spaces = &st.cfg.spaces;
        let Some(p) = spaces.find(&self.session.active,st.space_displays.len()) else { self.session.active.clear(); return };
        let now = Instant::now();
        if spaces.disabled { self.session.active.clear(); return; }
        let was_waiting = p.slots.iter().any(|s| self.session.pending.contains_key(&s.app));
        let mut failed = 0;
        for (j,i) in self.session.assign(st,p,start) {
            let s = &p.slots[j];
            if !wins::spaces::place(&st.wins[i],st.space_displays[s.screen],s) { failed += 1; }
        }
        if start {
            let ids = self.session.missing(st,p,now);
            if !ids.is_empty() {
                util::thread("workspace", move || {
                    for id in ids { apps::launch(&id,false); }
                });
            }
        }
        let waiting = p.slots.iter().any(|s| self.session.pending.get(&s.app).is_some_and(|t| *t > now));
        let left = p.slots.len() - self.session.assigned.len();
        self.session.pending.retain(|_,t| *t > now);
        if !spaces.follow && !waiting { self.session.active.clear(); }
        if waiting && start { self.later(Tick::Space, 30050); }
        if failed > 0 || !waiting && left > 0 && (start || was_waiting) {
            self.say(tr("Windows not placed"), &(left + failed).to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::{rect, spaces::Slot};
    use smooth_platform::util::SystemLook;

    #[test]
    fn one_window_one_slot_and_no_duplicate_launch() {
        let mut st = State::new(Default::default(), SystemLook { dark:true, transparency:true, animations:true, h24:true, polish:false, accent:None });
        let r = rect(0.,0.,1024.,768.);
        let slot = Slot::capture("demo".into(),0,r,r,false).unwrap();
        let layout = Layout { name:"test".into(), screens:1, slots:vec![slot.clone(),slot] };
        let mut run = Session::default();
        st.apps.push(apps::App { id:"demo".into(), ..Default::default() });
        let now = Instant::now();
        assert!(run.missing(&st,&layout,now).is_empty());
        st.cfg.spaces.launch = true;
        assert_eq!(run.missing(&st,&layout,now), ["demo"]);
        assert!(run.missing(&st,&layout,now).is_empty());
        let w = wins::Win { hwnd:1, monitor:1, exe:"demo.exe".into(), title:"private".into(), aumid:"".into(), pid:2, minimized:true };
        st.owner.insert(1, "demo".into());
        st.wins.push(w.clone());
        assert_eq!(run.assign(&st,&layout,false), [(0,0)]);
        assert!(run.assign(&st,&layout,true).is_empty());
        assert!(run.missing(&st,&layout,now + Duration::from_secs(31)).is_empty());
        st.owner.insert(2, "demo".into());
        st.wins.insert(0, wins::Win { hwnd:2, ..w });
        assert!(run.assign(&st,&layout,false).is_empty());
        st.cfg.spaces.follow = true;
        assert_eq!(run.assign(&st,&layout,false), [(1,0)]);
        st.wins.clear();
        st.apps.clear();
        assert!(run.missing(&st,&layout,now + Duration::from_secs(60)).is_empty());
    }
}
