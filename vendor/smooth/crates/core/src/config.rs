//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(Destination { Windows, Corner, Island, Pill });
choice!(Corner { BottomRight, TopLeft, TopRight, BottomLeft });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Maximized, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Lang { Auto, En, Pl, Ru });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
}

impl Island {
    pub const ALL: &'static [Island] =
        &[Island::Status, Island::Pill, Island::Apps, Island::Memory, Island::Cpu, Island::Disk, Island::Network, Island::Ai, Island::Github, Island::ScreenTime, Island::Wallpaper, Island::Tray];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    #[serde(skip_serializing_if = "crate::spaces::Spaces::empty")]
    pub spaces: crate::spaces::Spaces,
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub tools: Tools,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Card {
    Codex,
    Media,
    Time,
    Notifications,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub language: Lang,
    pub name: String,
    pub size: Size,
    /// Экран верхнего острова: left, primary, right, cursor, имя дисплея Windows или off.
    pub top_monitor: String,
    pub top_pin: Option<Card>,
    pub top_secondary: bool,
    pub top_briefs: bool,
    pub top_shelf: bool,
    pub top_adaptive: bool,
    pub top_hide_maximized: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub top_over_fullscreen: bool,
    pub top_wheel: bool,
    pub top_downloads: bool,
    pub top_devices: bool,
    pub top_mic: bool,
    pub top_tasks: bool,
    pub top_stack: bool,
    pub top_auto_width: bool,
    pub layout_bar: bool,
    pub layout_island: bool,
    pub layout_cursor: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub carousel: bool,
    pub top_line: bool,
    pub top_dot: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
    pub direct_updates: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub show_vpn: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub show_proxy: bool,
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub scroll_app: bool,
    pub move_next: bool,
    pub groups: bool,
    pub desktop: bool,
    pub progress: bool,
    pub per_app_hide: bool,
    pub group: BTreeMap<String, u8>,
    pub hide_for: BTreeMap<String, bool>,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub allow_music: bool,
    pub block_music: bool,
    pub music_allow: String,
    pub music_block: String,
    pub ignore_videos: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

choice!(FileManager { WinRust, Windows, Arke });

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tools {
    pub files: FileManager,
    pub disabled: std::collections::BTreeSet<String>,
    pub rust_search: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub prevent_return: bool,
    pub group_senders: bool,
    pub pause_apps: bool,
    pub hide_in_presentation: bool,
    pub window_switch: bool,
    pub keep_codes: bool,
    pub hide_instead: bool,
    pub in_pill: bool,
    pub placement: Option<Destination>,
    pub monitor: String,
    pub corner: Corner,
    pub badges: bool,
    pub max_popup: bool,
    pub banner_apps: Vec<String>,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub no_badge: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub private: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: Lang::Auto,
            name: String::new(),
            size: Size::Normal,
            top_monitor: "left".into(),
            top_pin: None,
            top_secondary: true,
            top_briefs: true,
            top_shelf: true,
            top_adaptive: true,
            top_hide_maximized: true,
            top_over_fullscreen: false,
            top_wheel: true,
            top_downloads: false,
            top_devices: false,
            top_mic: true,
            top_tasks: true,
            top_stack: true,
            top_auto_width: true,
            layout_bar: true,
            layout_island: true,
            layout_cursor: false,
            win_key: true,
            alt_tab: true,
            carousel: false,
            top_line: false,
            top_dot: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: true, direct_updates: true,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            show_vpn: false,
            show_proxy: false,
            order: vec![Disk, Memory, Cpu, Tray, Status, Pill, Apps],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            scroll_app: true,
            move_next: true,
            groups: true,
            desktop: false,
            progress: true,
            per_app_hide: true,
            group: BTreeMap::new(),
            hide_for: BTreeMap::new(),
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
        }
    }
}
impl Home {
    pub fn sources(&self) -> (String, String) {
        (if self.allow_music { self.music_allow.clone() } else { String::new() },
         if self.block_music { self.music_block.clone() } else { String::new() })
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, allow_music: false, block_music: false, music_allow: String::new(), music_block: String::new(), ignore_videos: false, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Alerts {
    pub fn destination(&self) -> Destination {
        self.placement.unwrap_or(if self.in_pill { Destination::Pill } else { Destination::Windows })
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, prevent_return: true, group_senders: true, pause_apps: true,
            hide_in_presentation: true, window_switch: true, keep_codes: false, hide_instead: false,
            in_pill: false, placement: None, monitor: String::new(), corner: Corner::default(), badges: true,
            max_popup: false, banner_apps: vec!["Telegram.TelegramDesktop".into(), "Chrome".into(), "MSEdge".into()],
            codes: false, seconds: 6, agents: Agents::Off, shots: true, muted: vec![], no_badge: vec![], private: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            spaces: section(&t, "spaces"),
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            tools: section(&t, "tools"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
        };
        c.repair();
        c
    }
    pub fn repair(&mut self) {
        self.spaces.repair();
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| *i != Island::Ai && seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_has_one_status_owner() {
        for c in [Config::default(), Config::parse("[general]\nupdates=true\n[bar]\norder=['ai','apps']")] {
            assert!(!c.bar.order.contains(&Island::Ai));
            assert!(c.general.updates);
            assert!(c.bar.all_screens);
        }
    }
    #[test]
    fn updates_can_be_disabled() {
        assert!(!Config::parse("[general]\nupdates=false").general.updates);
    }

    #[test]
    fn video_filter_is_optional_and_independent_of_music() {
        let c = Config::parse("[home]\nmedia=true\nignore_videos=true");
        assert!(c.home.media);
        assert!(toml::to_string(&c).unwrap().contains("ignore_videos = true"));
        assert!(toml::to_string(&Config::default()).unwrap().contains("ignore_videos = false"));
    }

    #[test]
    fn maximized_hide_is_opt_in_and_keeps_existing_modes() {
        assert_eq!(Config::parse("").bar.hide, Hide::Never);
        for (name, mode) in [("never", Hide::Never), ("covered", Hide::Covered), ("maximized", Hide::Maximized), ("always", Hide::Always)] {
            let cfg = Config::parse(&format!("[bar]\nhide = '{name}'"));
            assert_eq!(cfg.bar.hide, mode);
            assert_eq!(Config::parse(&toml::to_string(&cfg).unwrap()).bar.hide, mode);
        }
    }

    #[test]
    fn layout_switches_round_trip_independently() {
        let defaults = Config::parse("").general;
        assert!(defaults.layout_bar && defaults.layout_island && !defaults.layout_cursor);
        for mask in 0..8 {
            let mut cfg = Config::default();
            let g = &mut cfg.general;
            g.layout_bar = mask & 1 != 0;
            g.layout_island = mask & 2 != 0;
            g.layout_cursor = mask & 4 != 0;
            assert_eq!(Config::parse(&toml::to_string(&cfg).unwrap()).general, cfg.general);
        }
    }

    #[test]
    fn switcher_and_cursor_island_round_trip() {
        let mut cfg = Config::parse("");
        assert!(!cfg.general.carousel && !cfg.general.top_line);
        assert_eq!(cfg.general.top_monitor, "left");
        assert!(cfg.general.top_dot);
        cfg.general.carousel = true;
        cfg.general.top_line = true;
        cfg.general.top_dot = false;
        cfg.general.top_monitor = "cursor".into();
        let file = std::env::temp_dir().join(format!("vela-switcher-{}.toml", std::process::id()));
        cfg.save(&file).unwrap();
        let restored = Config::load(&file);
        std::fs::remove_file(file).unwrap();
        assert_eq!(restored.general, cfg.general);
    }

    #[test]
    fn island_switches_round_trip_independently() {
        let defaults = Config::parse("").general;
        assert!(defaults.top_secondary && defaults.top_briefs && defaults.top_shelf && defaults.top_adaptive);
        assert!(defaults.top_auto_width);
        assert!(defaults.top_hide_maximized);
        for mask in 0..64 {
            let mut cfg = Config::default();
            let g = &mut cfg.general;
            g.top_secondary = mask & 1 != 0;
            g.top_briefs = mask & 2 != 0;
            g.top_shelf = mask & 4 != 0;
            g.top_adaptive = mask & 8 != 0;
            g.top_auto_width = mask & 16 != 0;
            g.top_hide_maximized = mask & 32 != 0;
            assert_eq!(Config::parse(&toml::to_string(&cfg).unwrap()).general, cfg.general);
        }
    }

    #[test]
    fn island_pin_round_trips_and_unknown_values_use_auto() {
        assert_eq!(Config::parse("").general.top_pin, None);
        assert_eq!(Config::parse("[general]\ntop_pin='obsolete'").general.top_pin, None);
        let mut c = Config::default();
        for pin in [Some(Card::Codex), Some(Card::Media), Some(Card::Time), Some(Card::Notifications), None] {
            c.general.top_pin = pin;
            assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).general.top_pin, pin);
        }
    }

    #[test]
    fn tools_keep_their_own_preferences_and_ignore_invalid_providers() {
        let c = Config::parse("[tools]\nfiles = 'arke'\ndisabled = ['tasks', 'player']\nrust_search = true");
        assert_eq!(c.tools.files, FileManager::Arke);
        assert!(c.tools.rust_search && c.tools.disabled.contains("tasks"));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()).tools, c.tools);
        let c = Config::parse("[tools]\nfiles = '../other.exe'\ndisabled = ['calc']");
        assert_eq!(c.tools.files, FileManager::WinRust);
        assert!(c.tools.disabled.contains("calc"));
    }

    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
