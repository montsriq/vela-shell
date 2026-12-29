//! Выбор хранится только до выхода из Vela. Номера групп входят в формат .vela v2.
use serde_json::Value;
use smooth_core::config::Config;
use std::io;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Parts(pub u16);

impl Default for Parts {
    fn default() -> Self { Self((1 << Self::LABELS.len()) - 1) }
}

impl Parts {
    pub const LABELS: [&'static str; 15] = [
        "General", "Appearance", "Bar", "Dynamic Island", "Pinned apps", "Home panel",
        "Weather", "Notifications", "Start and search", "Shortcuts", "WinRust tools",
        "Games", "Clipboard and GitHub", "AI limits", "Workspaces",
    ];
    pub const BAR: u16 = 1 << 2;
    pub const ISLAND: u16 = 1 << 3;
    pub const PINS: u16 = 1 << 4;

    pub fn valid(self) -> bool { self.0 != 0 && self.0 <= Self::default().0 }

    pub fn labels(self) -> impl Iterator<Item = &'static str> {
        Self::LABELS.into_iter().enumerate().filter_map(move |(i, label)| (self.0 & (1 << i) != 0).then_some(label))
    }

    fn includes(self, section: &str, key: &str) -> bool {
        let group = match section {
            "general" if key.starts_with("top_") => Self::ISLAND,
            "general" if matches!(key, "win_key" | "alt_tab" | "carousel" | "media_keys" | "clips_key") => 1 << 9,
            "general" => 1,
            "look" => 1 << 1,
            "bar" if matches!(key, "pins" | "start_pins" | "tray_pins" | "icons" | "hidden_apps" | "group" | "hide_for") => Self::PINS,
            "bar" => Self::BAR,
            "home" => 1 << 5,
            "weather" => 1 << 6,
            "alerts" => 1 << 7,
            "search" => 1 << 8,
            "tools" => 1 << 10,
            "games" => 1 << 11,
            "feeds" => 1 << 12,
            "ai" => 1 << 13,
            "spaces" => 1 << 14,
            _ => return false,
        };
        self.0 & group != 0
    }

    pub fn subset(self, cfg: &Config) -> io::Result<Value> {
        let mut data = serde_json::to_value(cfg)?;
        if let Some(map) = data.as_object_mut() {
            map.retain(|section, value| {
                let Some(fields) = value.as_object_mut() else { return false };
                fields.retain(|key, _| self.includes(section, key));
                !fields.is_empty()
            });
        }
        Ok(data)
    }

    pub fn merge(self, local: &Config, incoming: &Config) -> io::Result<Config> {
        let mut data = Parts(Self::default().0 ^ self.0).subset(local)?;
        let selected = self.subset(incoming)?;
        for (section, value) in selected.as_object().ok_or(io::ErrorKind::InvalidData)? {
            if let Some(fields) = data[section].as_object_mut() {
                fields.extend(value.as_object().ok_or(io::ErrorKind::InvalidData)?.clone());
            } else {
                data[section] = value.clone();
            }
        }
        Ok(serde_json::from_value(data)?)
    }
}
