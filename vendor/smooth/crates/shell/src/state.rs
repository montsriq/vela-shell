//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island};
pub use smooth_core::config::Card;
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

mod notifications;

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Top(Option<Card>),
    Banners,
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    AppNotes(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    Layouts(isize, Vec<(isize, String)>),
    App(String),
    PinGroup(u8),
    DockOptions(String),
    Space(String, usize),
    DeleteSpace(String, usize),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Wallpaper,
    Spaces,
    Bar,
    Home,
    Search,
    Tools,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Privacy,
    Transfer,
    About,
}
impl Page {
    pub const ALL: [Page; 14] = [Page::General, Page::Look, Page::Wallpaper, Page::Bar, Page::Spaces, Page::Home, Page::Search, Page::Tools, Page::Alerts, Page::Keys, Page::Feeds, Page::Privacy, Page::Transfer, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Space,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Name,
    MusicAllow,
    MusicBlock,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    IconSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    Layout(isize, isize),
    Layouts,
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Tool(crate::tools::Tool),
    Admin(String),
    NextDisplay(String),
    SaveSpace(Option<String>),
    ApplySpace(String),
    ShowDesktop,
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Card(Card),
    Dot,
    Shelf,
    ClearShelf,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    PinTodo(usize),
    PinReminder(usize),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    Banner { item: Rc<Toast>, open: bool },
    TestBanner,
    HideToast(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    AppNotesClear(Vec<u32>),
    PauseApp(String, i64),
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    Background(crate::background::Action),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Update,
    ColorPicker,
    Transfer(crate::transfer::Action),
    Cloud(crate::transfer::sync::Action),
    Parts(crate::transfer::Parts),
    Quit,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    Update,
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Fetching(f32),
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub id: u32,
    pub source: String,
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    Next(usize),
    Idle,
}

pub struct State {
    pub has_backup: bool,
    pub parts: crate::transfer::Parts,
    pub cloud: crate::transfer::sync::State,
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub tools: crate::tools::Inventory,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub mic_since: Option<Instant>,
    pub download_bytes: u64,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    dismissed: HashSet<(u32, String, i64)>,
    pub paused_apps: HashMap<String, i64>,
    pub presenting: bool,
    pub mirrored: bool,
    next_local: u32,
    pub badges: HashMap<String, Vec<u32>>,
    pub displays: Vec<os::util::Monitor>,
    pub space_displays: Vec<isize>,
    pub notes_denied: bool,
    pub notice_display: Option<isize>,
    pub toast: Option<Toast>,
    pub banners: Vec<Rc<Toast>>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub app_volume: Option<(String, isize, f32)>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub background: crate::background::Panel,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub top_card: Option<Card>,
    pub shelf: crate::drop::Shelf,
    pub brief: Option<crate::views::island::Brief>,
    pub layout_id: isize,
    pub layout_tag: String,
    pub codex: Option<crate::codex::Status>,
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub slide: smooth_motion::Animated,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            has_backup: false,
            parts: Default::default(),
            cloud: Default::default(),
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            tools: crate::tools::Inventory::default(),
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            mic_since: None,
            download_bytes: 0,
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            dismissed: HashSet::new(),
            paused_apps: HashMap::new(),
            presenting: false,
            mirrored: false,
            next_local: u32::MAX,
            badges: HashMap::new(),
            displays: vec![],
            space_displays: vec![],
            notes_denied: false,
            notice_display: None,
            toast: None,
            banners: vec![],
            code: None,
            shot: None,
            app_volume: None,
            volume_until: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            background: Default::default(),
            recent: vec![],
            timer: None,
            top_card: None,
            shelf: Default::default(),
            brief: None,
            layout_id: 0,
            layout_tag: String::new(),
            codex: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            slide: smooth_motion::Animated::new(0.0),
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        self.notification_source(&n.aumid, &n.app)
    }
    pub fn notification_source(&self, id: &str, name: &str) -> String {
        let name = if id == MAX_LOCAL { "MAX" } else { name };
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == name)).map_or(id, |a| &a.id).to_owned()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn cinema(&self) -> Option<crate::tools::Tool> {
        let tool = crate::tools::CINEMA;
        tool.route(&self.cfg.tools, &self.tools).map(|_| tool)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        let mut tasks = if self.own_only(monitor) {
            smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
        } else { self.tasks.clone() };
        if self.cfg.bar.groups {
            tasks.retain(|t| !t.pinned || !t.windows.is_empty() || self.badges.contains_key(&t.id) || self.group_id(&t.id).is_none());
        }
        tasks
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    pub fn volume_here(&self, monitor: isize, now: Instant) -> bool {
        self.volume_until.is_some_and(|t| t > now) && self.app_volume.as_ref().is_none_or(|v| v.1 == monitor)
    }
    pub fn pill(&self, monitor: isize) -> Pill {
        let now = Instant::now();
        let here = self.notice_display == Some(monitor);
        let toast = self.toast.as_ref().filter(|_| here).map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_here(monitor, now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if here && self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some(i) = self.next_event() {
            Pill::Next(i)
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// An event starting within the hour.
    fn next_event(&self) -> Option<usize> {
        self.events.iter().position(|e| !e.all_day && e.start >= self.now - 300 && e.start <= self.now + 3600)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn add_max_note(&mut self, title: String, body: String) -> os::notify::Note {
        while self.notes.iter().any(|n| n.id == self.next_local) { self.next_local -= 1; }
        let note = os::notify::Note { id: self.next_local, app: "MAX".into(), aumid: MAX_LOCAL.into(),
            title, body, at: os::util::now(), face: None, link: None };
        self.next_local -= 1;
        self.notes.insert(0, note.clone());
        let mut count = 0;
        self.notes.retain(|n| n.aumid != MAX_LOCAL || { count += 1; count <= 20 });
        if count > 20 { self.reconcile_previews(); }
        note
    }
    // Локальные номера убывают. Новые сообщения во время просмотра оставляем на панели.
    pub fn max_snapshot(&self) -> Option<u32> {
        self.notes.iter().any(|n| n.aumid == MAX_LOCAL).then_some(self.next_local)
    }
    pub fn clear_max_snapshot(&mut self, snapshot: Option<u32>) -> bool {
        let Some(last) = snapshot else { return false };
        let ids: Vec<_> = self.notes.iter().filter(|n| n.aumid == MAX_LOCAL && n.id > last).map(|n| n.id).collect();
        if ids.is_empty() { return false; }
        self.dismiss_notes(&ids);
        true
    }
    pub fn replace_windows_notes(&mut self, mut notes: Vec<os::notify::Note>) {
        if !self.cfg.alerts.prevent_return { self.dismissed.clear(); }
        if !self.dismissed.is_empty() {
            self.dismissed.retain(|(id, source, at)| notes.iter().any(|n| n.id == *id && n.aumid == *source && n.at == *at));
            notes.retain(|n| !self.dismissed.contains(&(n.id, n.aumid.clone(), n.at)));
        }
        // Локальные карточки не входят в снимок Windows и не должны попасть в RemoveNotification.
        self.notes.retain(|n| n.aumid == MAX_LOCAL && !notes.iter().any(|other| other.id == n.id));
        if !self.notes.is_empty() {
            notes.append(&mut self.notes);
            notes.sort_by_key(|n| std::cmp::Reverse(n.at));
        }
        self.notes = notes;
        self.reconcile_previews();
    }
    pub fn windows_ids(&self, ids: &[u32]) -> Vec<u32> {
        self.notes.iter().filter(|n| n.aumid != MAX_LOCAL && ids.contains(&n.id)).map(|n| n.id).collect()
    }
    pub fn card_allowed(&self, n: &os::notify::Note) -> bool {
        !self.has_alert_rule(&self.cfg.alerts.muted, n)
            && !(self.cfg.alerts.pause_apps && self.paused_apps.get(&self.sender(n)).is_some_and(|until| *until > os::util::now()))
    }
    pub fn private_note(&self, n: &os::notify::Note) -> bool {
        (self.cfg.alerts.hide_in_presentation && self.presenting) || self.has_alert_rule(&self.cfg.alerts.private, n)
    }
    pub fn preview_note<'a>(&self, n: &'a os::notify::Note) -> std::borrow::Cow<'a, os::notify::Note> {
        if !self.private_note(n) { return std::borrow::Cow::Borrowed(n); }
        let mut hidden = n.clone();
        hidden.title.clear();
        hidden.body = smooth_core::i18n::tr("New message").into();
        hidden.face = None;
        std::borrow::Cow::Owned(hidden)
    }
    pub fn refresh_badges(&mut self) {
        self.badges.clear();
        if self.cfg.alerts.badges {
            let hidden: HashSet<_> = self.cfg.alerts.no_badge.iter().map(|raw| self.notification_source(raw, "")).collect();
            for n in &self.notes {
                let id = self.sender(n);
                if !id.is_empty() && !hidden.contains(&id) && !hidden.contains(&n.aumid) {
                    self.badges.entry(id).or_default().push(n.id);
                }
            }
        }
    }
    pub fn dismiss_notes(&mut self, ids: &[u32]) {
        if self.cfg.alerts.prevent_return {
            self.dismissed.extend(self.notes.iter().filter(|n| n.aumid != MAX_LOCAL && ids.contains(&n.id))
                .map(|n| (n.id, n.aumid.clone(), n.at)));
        }
        self.notes.retain(|n| !ids.contains(&n.id));
        if self.code.as_ref().is_some_and(|c| ids.contains(&c.id)) { self.code = None; }
        self.banners.retain(|t| !ids.contains(&t.note.id));
        if self.toast.as_ref().is_some_and(|t| ids.contains(&t.note.id)) {
            self.toast = None;
        }
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

pub const MAX_LOCAL: &str = "WinRust.Local.MAX";

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_selected_bar_becomes_a_notification() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        let idle = st.pill(1);
        st.notice_display = Some(2);
        st.toast = Some(crate::updates::notice(10));
        assert!(st.pill(2) == Pill::Toast);
        assert!(st.pill(1) == idle);
        st.notice_display = None;
        assert!(st.pill(2) == idle);
    }

    #[test]
    fn max_visit_only_clears_older_local_cards() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        st.cfg.alerts.badges = true;
        let old = st.add_max_note("MAX".into(), "1".into());
        let mut other = old.clone();
        other.id = 42;
        other.aumid = "Windows.MAX".into();
        st.replace_windows_notes(vec![other]);
        let visit = st.max_snapshot();
        let new = st.add_max_note("MAX".into(), "2".into());
        st.toast = Some(Toast { note: new.clone(), until: Instant::now(), to: To::Sender });
        assert!(st.clear_max_snapshot(visit));
        assert!(!st.clear_max_snapshot(visit));
        st.refresh_badges();
        assert_eq!(st.badges[MAX_LOCAL], [new.id]);
        assert_eq!(st.toast.as_ref().unwrap().note.id, new.id);
        assert!(st.clear_max_snapshot(st.max_snapshot()));
        st.refresh_badges();
        assert!(!st.badges.contains_key(MAX_LOCAL));
        assert!(st.toast.is_none());
        assert_eq!(st.windows_ids(&[42]), [42]);
    }

    #[test]
    fn local_max_notes_are_separate_from_windows() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        st.apps.push(os::apps::App { id: "pinned".into(), name: "MAX".into(), ..Default::default() });
        let n = st.add_max_note("Тест".into(), "Сообщение".into());
        let mut mail = n.clone();
        mail.aumid = "Mail".into();
        mail.app = "Mail".into();
        mail.id = 42;
        st.replace_windows_notes(vec![mail]);
        st.refresh_badges();
        assert_eq!(st.badges["pinned"], [n.id]);
        assert_eq!(st.windows_ids(&[n.id, 42]), [42]);
        st.dismiss_notes(&[n.id]);
        st.replace_windows_notes(vec![]);
        assert!(st.notes.is_empty());
    }

    #[test]
    fn badges_count_current_notifications_per_sender() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        let telegram = "Telegram.TelegramDesktop";
        st.apps.push(os::apps::App { id: telegram.into(), name: "Telegram".into(), ..Default::default() });
        for (id, app) in [(1, telegram), (2, "Telegram.TelegramDesktop.work"), (3, telegram), (4, "Mail")] {
            st.notes.push(os::notify::Note { id, app: app.into(), aumid: app.into(), title: String::new(), body: String::new(), at: 0, face: None, link: None });
        }
        st.refresh_badges();
        assert_eq!(st.badges[telegram], [1, 2, 3]);
        assert_eq!(st.badges["Mail"], [4]);
        st.cfg.alerts.no_badge.push(telegram.into());
        st.refresh_badges();
        assert!(!st.badges.contains_key(telegram));
        assert_eq!(st.badges["Mail"], [4]);
        let mut msg = st.notes[1].clone();
        msg.title = "Sender".into();
        msg.body = "Private".into();
        assert!(st.card_allowed(&msg));
        st.cfg.alerts.private.push(telegram.into());
        let hidden = st.preview_note(&msg);
        assert!(hidden.title.is_empty() && hidden.body != msg.body);
        assert_eq!(msg.body, "Private");
        st.cfg.alerts.muted.push(telegram.into());
        assert!(!st.card_allowed(&msg));
        assert!(st.card_allowed(&st.notes[3]));
        st.cfg.alerts.no_badge.clear();
        st.cfg.alerts.badges = false;
        st.refresh_badges();
        assert!(st.badges.is_empty());
        st.cfg.alerts.badges = true;
        st.dismiss_notes(&[1]);
        st.refresh_badges();
        assert_eq!(st.badges[telegram], [2, 3]);
        let visible = st.badges[telegram].clone();
        let mut late = st.notes[0].clone();
        late.id = 5;
        st.notes.push(late);
        st.dismiss_notes(&visible);
        st.refresh_badges();
        assert_eq!(st.badges["Mail"], [4]);
        assert_eq!(st.badges[telegram], [5]);
        st.dismiss_notes(&[4, 5]);
        st.refresh_badges();
        assert!(st.badges.is_empty());
    }

    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
}
