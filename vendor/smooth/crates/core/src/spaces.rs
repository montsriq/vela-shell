//! Положение окна в долях рабочей области. Без заголовков, путей и аргументов запуска.
use crate::{rect, Rect};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spaces {
    pub disabled: bool,
    pub launch: bool,
    pub follow: bool,
    pub layouts: Vec<Layout>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub name: String,
    pub screens: usize,
    pub slots: Vec<Slot>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub app: String,
    pub screen: usize,
    edges: [u16; 4],
    pub max: bool,
}

impl Slot {
    pub fn capture(app: String, screen: usize, work: Rect, r: Rect, max: bool) -> Option<Self> {
        let part = |x: f32, w: f32| ((x / w).clamp(0., 1.) * 10000.).round() as u16;
        let edges = [part(r.x-work.x, work.w), part(r.y-work.y, work.h),
            part(r.right()-work.x, work.w), part(r.bottom()-work.y, work.h)];
        let slot = Self { app, screen, edges, max };
        slot.valid().then_some(slot)
    }
    fn valid(&self) -> bool {
        let [l,t,r,b] = self.edges;
        !self.app.is_empty() && self.app.len() <= 512 && !self.app.contains(['/', '\\', ':'])
            && !self.app.chars().any(char::is_control) && l < r && t < b && r <= 10000 && b <= 10000
    }
    pub fn bounds(&self, work: Rect) -> Rect {
        let [l,t,r,b] = self.edges.map(|v| v as f32 / 10000.);
        let w = ((r-l)*work.w).round().max(120.).min(work.w);
        let h = ((b-t)*work.h).round().max(80.).min(work.h);
        rect(work.x + (l*work.w).round().min(work.w-w), work.y + (t*work.h).round().min(work.h-h), w, h)
    }
}

impl Spaces {
    pub fn empty(&self) -> bool { *self == Self::default() }
    pub fn find(&self, name: &str, screens: usize) -> Option<&Layout> {
        self.layouts.iter().find(|p| p.name == name && p.screens == screens)
    }
    pub fn put(&mut self, name: String, screens: usize, slots: Vec<Slot>) {
        if let Some(p) = self.layouts.iter_mut().find(|p| p.name == name && p.screens == screens) {
            p.slots = slots;
        } else {
            self.layouts.push(Layout { name, screens, slots });
        }
    }
    pub fn repair(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.layouts.retain(|p| {
            (1..=16).contains(&p.screens) && (1..=64).contains(&p.slots.len())
                && !p.name.trim().is_empty() && p.name.chars().count() <= 32 && !p.name.chars().any(char::is_control)
                && p.slots.iter().all(|s| s.screen < p.screens && s.valid())
                && seen.insert((p.name.clone(), p.screens))
        });
        self.layouts.truncate(32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::Config, rect};

    #[test]
    fn left_screen_scales_and_clamps_to_work_area() {
        let work = rect(-1920., 0., 1920., 1040.);
        let slot = Slot::capture("editor".into(), 0, work, rect(-1930., -8., 970., 1080.), false).unwrap();
        assert_eq!(slot.bounds(rect(0., 40., 1440., 900.)), rect(0., 40., 720., 900.));
        assert!(Slot::capture("editor".into(), 0, work, rect(10., 20., 100., 200.), false).is_none());
    }

    #[test]
    fn save_reload_and_separate_laptop_variant() {
        let mut c = Config::default();
        for n in [2, 1, 2] {
            let area = rect(0., 0., 1920., 1080.);
            let slot = Slot::capture("app".into(), n-1, area, area, n == 2).unwrap();
            c.spaces.put("Работа".into(), n, vec![slot]);
        }
        let loaded = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(loaded, c);
        assert_eq!(c.spaces.layouts.len(), 2);
        assert!(c.spaces.find("Работа", 2).unwrap().slots[0].max);
        assert!(!c.spaces.find("Работа", 1).unwrap().slots[0].max);
        assert!(c.spaces.find("Работа", 3).is_none());
        c.spaces.layouts[0].slots[0].app = r"C:\private\test.exe".into();
        c.repair();
        assert_eq!(c.spaces.layouts.len(), 1);
    }
}
