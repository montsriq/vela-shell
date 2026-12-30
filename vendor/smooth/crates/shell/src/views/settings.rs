//! Settings. Each page is a list of rows; every change applies at once.
use crate::tools;
use smooth_compose::{Align, TextStyle};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::i18n::tr;
use smooth_core::release::Version;
use smooth_core::{rect, Rect};
use std::rc::Rc;
mod background;
mod alerts;
mod spaces;

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
const NAV: f32 = 216.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Wallpaper => (g::PICTURE, tr("Wallpaper")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Spaces => (g::SCREEN, tr("Workspaces")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Tools => (g::APPS, tr("WinRust tools")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::INFO, tr("About")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::Transfer => (g::DOWNLOAD, tr("Transfer settings")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, 15.0, 600, c.text);
    nav.cut_top(6.0);
    let item_height = (nav.h / Page::ALL.len() as f32).min(40.0);
    for x in Page::ALL {
        let r = nav.cut_top(item_height).inset(0.0, 1.5);
        let on = x == p;
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(page(p).1, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(ROW_PAD, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        // Одинаковый расчёт при измерении прокрутки и при отрисовке.
        let w = (self.a.w - ROW_PAD * 2.0 - ctl - 12.0).max(1.0);
        let lines = if sub.is_empty() { 0.0 } else if self.ui.p.measure(sub, 12.0, 400) <= w { 18.0 } else {
            self.ui.p.shared().measure(sub, 12.0, 400, Some(w)).1.ceil().max(18.0)
        };
        let height = (20.0 + lines + 18.0).max(44.0);
        let r = self.a.cut_top(height + 8.0).inset(0.0, 4.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            let hint = rect(q.x, q.y + 29.0, w, lines);
            if lines > 18.0 {
                self.ui.p.text(sub, hint, TextStyle { wrap: true, ..Ui::style(12.0, 400, c.dim, Align::Left) });
            } else {
                self.ui.text(sub, hint, 12.0, 400, c.dim);
            }
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        let w = items.iter().map(|i| self.ui.p.measure(i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let available = self.a.w - 2.0 * ROW_PAD;
        let label = self.ui.p.measure(title, 13.5, 400).ceil() + 12.0;
        let inline = (available - label).min(available * 0.68);
        let hint_width = available - (w * items.len() as f32).min(inline) - 12.0;
        let stacked = (w - 12.0) * items.len() as f32 > inline
            || !sub.is_empty() && self.ui.p.measure(sub, 12.0, 400) > hint_width
                && self.ui.p.shared().measure(sub, 12.0, 400, Some(hint_width)).1 > 36.0;
        let r = if stacked {
            let h = if sub.is_empty() { 0.0 } else { self.ui.p.shared().measure(sub, 12.0, 400, Some(available)).1.ceil() };
            let r = self.a.cut_top(84.0 + h).inset(0.0, 4.0);
            if self.dry { return; }
            self.ui.p.fill(r, ROW_RADIUS, self.ui.c.card);
            let mut a = r.inset(ROW_PAD, 8.0);
            self.ui.text(title, a.cut_top(20.0), 13.5, 400, self.ui.c.text);
            if !sub.is_empty() { self.ui.para(sub, a.cut_top(h), 12.0, self.ui.c.dim); }
            a.cut_bottom(34.0)
        } else {
            let w = (w * items.len() as f32).min(inline);
            let Some(q) = self.row(title, sub, w) else { return };
            rect(q.right() - w, q.cy() - 17.0, w, 34.0)
        };
        let v: Vec<_> = items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect();
        let from = self.ui.out.spots.len();
        self.ui.segments(r, &v);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
    }
}

fn banner_position(l: &mut List) {
    let st = l.ui.st;
    let a = &st.cfg.alerts;
    let pair = st.displays.len() == 2 && st.displays[0].x != st.displays[1].x;
    let names: Vec<_> = st.displays.iter().enumerate().map(|(i, m)| {
        if pair { tr(if i == 0 { "Left" } else { "Right" }).to_owned() }
        else { m.name.rsplit("DISPLAY").next().unwrap_or(&m.name).to_owned() }
    }).collect();
    let mut screens: Vec<Pick> = vec![(tr("Primary"), a.monitor.is_empty(), Rc::new(|c| c.alerts.monitor.clear()))];
    for (m, label) in st.displays.iter().zip(&names) {
        let name = m.name.clone();
        screens.push((label, name == a.monitor, Rc::new(move |c| c.alerts.monitor.clone_from(&name))));
    }
    let hint = if screens.iter().any(|s| s.1) { tr("Full screen? Use a free display.") } else { tr("Display disconnected. Using primary.") };
    l.pick(tr("Notification display"), hint, &screens);
    if a.destination() != Destination::Corner { return; }
    let corners = [(Corner::TopLeft, tr("Top left")), (Corner::TopRight, tr("Top right")),
        (Corner::BottomLeft, tr("Bottom left")), (Corner::BottomRight, tr("Bottom right"))];
    let title = tr("Screen corner");
    let selected = corners.iter().find(|c| c.0 == a.corner).unwrap().1;
    let width = 216.0;
    let Some(q) = l.row(title, selected, width) else { return };
    let ui = &mut l.ui;
    let items = corners.map(|(corner, _)| (String::new(), corner == a.corner, Act::Set(Rc::new(move |c| c.alerts.corner = corner))));
    let from = ui.out.spots.len();
    ui.segments(rect(q.right() - width, q.cy() - 17.0, width, 34.0), &items);
    for (spot, (corner, name)) in ui.out.spots[from..].iter_mut().zip(corners) {
        let r = spot.r.center(22.0, 16.0);
        let (x, y) = super::banners::anchor(corner);
        let color = if corner == a.corner { ui.c.accent } else { ui.c.dim };
        ui.p.stroke(r, 3.0, 1.5, color);
        ui.p.fill(rect(r.x + 3.0 + x * 8.0, r.y + 3.0 + y * 5.0, 8.0, 5.0), 1.5, color);
        spot.label = name.into();
        spot.detail = title.into();
        spot.tip = Some(name.into());
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            l.pick(tr("Language"), "", picks!(cfg.general.language, general.language; tr("Automatic") => Lang::Auto, "Русский" => Lang::Ru, "English" => Lang::En, "Polski" => Lang::Pl));
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section(tr("Keyboard layout"));
            l.toggle(tr("Show beside the clock"), tr("Click the language to switch layouts"), cfg.general.layout_bar, |c| c.general.layout_bar ^= true);
            l.toggle(tr("Show changes in Dynamic Island"), "", cfg.general.layout_island, |c| c.general.layout_island ^= true);
            l.toggle(tr("Show changes beside the pointer"), "", cfg.general.layout_cursor, |c| c.general.layout_cursor ^= true);
            l.section("Windows");
            l.note(tr("The Windows taskbar hides while this runs"));
            l.toggle(tr("Step aside for games"), tr("Hides everything and lets go of the keyboard while a game is full screen"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Wallpaper => background::draw(l),
        Page::Look => {
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            accent(l);
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Spaces => spaces::draw(l),
        Page::Bar => {
            l.section("Dynamic Island");
            l.pick(
                tr("Island screen"),
                "",
                picks!(cfg.general.top_monitor, general.top_monitor;
                    tr("Left") => "left".to_owned(), tr("Primary") => "primary".to_owned(),
                    tr("Right") => "right".to_owned(), tr("Cursor") => "cursor".to_owned(), tr("Off") => "off".to_owned()),
            );
            let g = &cfg.general;
            l.toggle("DOT", tr("Chat with your dot"), g.top_dot, |c| c.general.top_dot ^= true);
            l.toggle(tr("Thin line"), tr("Hover to open the island"), g.top_line, |c| c.general.top_line ^= true);
            l.toggle(tr("Automatic width"), tr("Fit the compact island to its contents"), g.top_auto_width, |c| c.general.top_auto_width ^= true);
            let follows = g.top_monitor == "cursor";
            let pinned = g.top_over_fullscreen && !follows;
            let hide = g.top_hide_maximized;
            let hint = if follows { "Follow the pointer between screens, except in full screen" } else if pinned { "Stay above windows, including F11" } else if hide { "Hide over maximised windows and F11" } else { "Hide only in full screen" };
            let modes: [Pick; 3] = [
                (tr("Auto-hide"), hide && !pinned, Rc::new(|c| { c.general.top_hide_maximized = true; c.general.top_over_fullscreen = false; })),
                (tr("Above windows"), !hide && !pinned, Rc::new(|c| { c.general.top_hide_maximized = false; c.general.top_over_fullscreen = false; })),
                (tr("Always"), pinned, Rc::new(|c| { c.general.top_hide_maximized = false; c.general.top_over_fullscreen = true; })),
            ];
            l.pick(tr("Island visibility"), tr(hint), if follows { &modes[..2] } else { &modes });
            l.toggle(tr("Second activity"), tr("Music controls, Codex or a timer beside the main card"), g.top_secondary, |c| c.general.top_secondary ^= true);
            l.toggle(tr("Brief alerts"), tr("Task completed, timer finished or audio output changed"), g.top_briefs, |c| c.general.top_briefs ^= true);
            l.toggle(tr("File shelf"), tr("Drop files on the island, then drag them out to copy"), g.top_shelf, |c| c.general.top_shelf ^= true);
            l.toggle(tr("Leave room for tabs"), tr("Move down when a window reaches the top edge"), g.top_adaptive, |c| c.general.top_adaptive ^= true);
            l.toggle(tr("Scroll through cards"), "", cfg.general.top_wheel, |c| c.general.top_wheel ^= true);
            l.section(tr("Activity strip"));
            l.toggle(tr("Download progress"), tr("Download size or reported percentage"), cfg.general.top_downloads, |c| c.general.top_downloads ^= true);
            l.toggle(tr("Bluetooth and charge"), tr("Show charge when available"), cfg.general.top_devices, |c| c.general.top_devices ^= true);
            l.toggle(tr("Microphone and duration"), "", cfg.general.top_mic, |c| c.general.top_mic ^= true);
            l.toggle(tr("Pin tasks and reminders"), "", cfg.general.top_tasks, |c| c.general.top_tasks ^= true);
            l.toggle(tr("Multiple activities"), "", cfg.general.top_stack, |c| c.general.top_stack ^= true);
            l.section(tr("Network indicators"));
            l.toggle("VPN", tr("IPv4 route and incoming traffic"), cfg.bar.show_vpn, |c| c.bar.show_vpn ^= true);
            l.toggle(tr("Proxy"), tr("System proxy and local port"), cfg.bar.show_proxy, |c| c.bar.show_proxy ^= true);
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            if cfg.bar.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            l.pick(
                tr("Hide by itself"),
                tr("Touch the edge of the screen to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered,
                    tr("Maximised") => Hide::Maximized, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Maximized => l.note(tr("Only hide the bar on the screen with a maximised window. Moving a window over the bar keeps it visible.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            l.section(tr("Islands"));
            l.note(tr("Drag islands along the bar to arrange them."));
            l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            for i in Island::ALL.iter().copied().filter(|i| !i.fixed() && !matches!(i, Island::Tray | Island::Ai)) {
                let on = cfg.bar.order.contains(&i);
                l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
            }
            if cfg.bar.order.contains(&Island::Disk) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            l.section(tr("Apps"));
            l.section(tr("Dock actions"));
            l.toggle(tr("App volume on scroll"), "", cfg.bar.scroll_app, |c| c.bar.scroll_app ^= true);
            l.toggle(tr("Move to next display"), tr("Right-click an app for options"), cfg.bar.move_next, |c| c.bar.move_next ^= true);
            l.toggle(tr("Pinned groups"), tr("Keep running apps and badges visible"), cfg.bar.groups, |c| c.bar.groups ^= true);
            l.toggle(tr("Show desktop"), "", cfg.bar.desktop, |c| c.bar.desktop ^= true);
            l.toggle(tr("Progress under icons"), tr("When available in window titles"), cfg.bar.progress, |c| c.bar.progress ^= true);
            l.toggle(tr("Auto-hide by app"), tr("Right-click an app for options"), cfg.bar.per_app_hide, |c| c.bar.per_app_hide ^= true);
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = cfg.bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Ignore videos"), tr("Hide controls for videos and YouTube. Keep music players."), cfg.home.ignore_videos, |c| c.home.ignore_videos ^= true);
            l.toggle(tr("Only selected sources"), "", cfg.home.allow_music, |c| c.home.allow_music ^= true);
            if cfg.home.allow_music {
                l.field(tr("Allowed apps"), tr("Use commas between app IDs"), Field::MusicAllow, "Spotify, Chrome");
            }
            l.toggle(tr("Exclude sources"), "", cfg.home.block_music, |c| c.home.block_music ^= true);
            if cfg.home.block_music {
                l.field(tr("Blocked apps"), tr("Use commas between app IDs"), Field::MusicBlock, "Spotify, Chrome");
            }
            if cfg.home.allow_music || cfg.home.block_music {
                if let Some(t) = &st.track {
                    let source = t.app.rsplit(['\\', '/']).next().unwrap_or("");
                    l.note(&format!("{} · {source}", tr("Current source")));
                }
            }
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), "", cfg.search.files, |c| c.search.files ^= true);
            if cfg.search.files {
                l.toggle(
                    tr("WinRust index"),
                    tr("If the service is unavailable, Windows handles the search"),
                    cfg.tools.rust_search,
                    |c| c.tools.rust_search ^= true,
                );
            }
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.button(tr("WinRust tools"), "", tr("Open settings"), Act::Open(What::Settings(Page::Tools)));
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Tools => tool_rows(l),
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            let mode = cfg.alerts.destination();
            l.pick(tr("Show alerts"), "", picks!(Some(mode), alerts.placement;
                "Windows" => Some(Destination::Windows), tr("Corner") => Some(Destination::Corner),
                tr("Pill") => Some(Destination::Pill), tr("Island") => Some(Destination::Island)));
            if matches!(mode, Destination::Corner | Destination::Pill) { banner_position(l); }
            if mode != Destination::Windows {
                l.button(tr("Test notification"), tr("App icon, sender and short message"), tr("Show"), Act::TestBanner);
                if !cfg.alerts.banner_apps.is_empty() {
                    l.toggle(tr("ChatGPT notifications"), tr("Show the title and message without Windows quick reply"),
                        crate::native_banners::has_chatgpt(&cfg.alerts.banner_apps),
                        |c| crate::native_banners::toggle_chatgpt(&mut c.alerts.banner_apps));
                }
                l.toggle(tr("MAX banners"), tr("Read banners locally and keep the MAX sound"), cfg.alerts.max_popup, |c| c.alerts.max_popup ^= true);
            }
            l.toggle(tr("App icon badges"), tr("Count notifications in the notification center"), cfg.alerts.badges, |c| c.alerts.badges ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.toggle(tr("Prevent returning notifications"), tr("Ignore old entries while Windows catches up"), cfg.alerts.prevent_return, |c| c.alerts.prevent_return ^= true);
            l.toggle(tr("Group by sender"), tr("Keep messages together in the app list"), cfg.alerts.group_senders, |c| c.alerts.group_senders ^= true);
            l.toggle(tr("App pauses"), tr("Pause banners until you resume or exit Vela"), cfg.alerts.pause_apps, |c| c.alerts.pause_apps ^= true);
            l.toggle(tr("Presentation privacy"), tr("While mirroring displays or using Windows presentation mode"), cfg.alerts.hide_in_presentation, |c| c.alerts.hide_in_presentation ^= true);
            l.toggle(tr("Switch to windows"), tr("Show window previews from the notification list"), cfg.alerts.window_switch, |c| c.alerts.window_switch ^= true);
            l.toggle(tr("Keep opened messages"), tr("Only remove messages with the dismiss button"), cfg.alerts.hide_instead, |c| c.alerts.hide_instead ^= true);
            if cfg.alerts.codes {
                l.toggle(tr("Save login codes in history"), tr("Store detected codes on this computer"), cfg.alerts.keep_codes, |c| c.alerts.keep_codes ^= true);
            }
            l.section(tr("From other programs"));
            alerts::applications(l);
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            if cfg.alerts.banner_apps.is_empty() {
                l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
            } else {
                l.button(tr("Windows notifications"), tr("Sound and history stay in Windows"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
            }
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.pick(tr("Window layout"), "", picks!(cfg.general.carousel, general.carousel;
                tr("Grid") => false, tr("Carousel") => true));
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Transfer => {
            use crate::transfer::{Action, Parts};
            use crate::transfer::sync::Action as Cloud;
            let sync = &st.cloud;
            l.section(tr("Google Drive"));
            if sync.busy {
                l.row(tr("Automatic sync"), sync.message(), 0.0);
            } else {
                if sync.conflict.is_some() {
                    l.note(sync.message());
                    let cells = l.a.cut_top(48.0).inset(0.0, 7.0).columns(2, 8.0);
                    if !l.dry {
                        for ((label, action), r) in [("Keep this PC's settings", Cloud::UsePc), ("Use Google Drive settings", Cloud::UseDrive)].into_iter().zip(cells) {
                            l.ui.button(r, None, tr(label), Kind::Normal, Act::Cloud(action));
                        }
                    }
                } else if sync.needs_login() {
                    l.button(tr("Automatic sync"), sync.message(), tr("Sign in with Google"), Act::Cloud(Cloud::Connect));
                } else {
                    l.button(tr("Automatic sync"), sync.message(), tr("Sync now"), Act::Cloud(Cloud::Check));
                }
                if !sync.configured {
                    l.button(tr("Add google-desktop.json to this folder"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
                }
                if sync.connected {
                    l.button(tr("Stop syncing on this PC"), tr("The copy in Google Drive will remain"), tr("Disconnect Google"), Act::Cloud(Cloud::Disconnect));
                }
            }
            l.note(tr("Sync includes all portable settings, pins, city and last Cinema service. File selection below does not affect sync."));
            let parts = st.parts;
            let all = parts == Parts::default();
            let count = format!("{} · {} / {}", tr("Import and export"), parts.0.count_ones(), Parts::LABELS.len());
            l.button(&count, "", if all { tr("Deselect all") } else { tr("Select all") }, Act::Parts(if all { Parts(0) } else { Parts::default() }));
            let columns = if l.a.w < 480.0 { 1 } else { 2 };
            for (i, row) in Parts::LABELS.chunks(columns).enumerate() {
                let cells = l.a.cut_top(50.0).columns(columns, 8.0);
                for (j, (&label, a)) in row.iter().zip(cells).enumerate() {
                    let bit = 1 << (i * columns + j);
                    let mut cell = List { ui: l.ui, a, dry: l.dry };
                    cell.switch(tr(label), "", parts.0 & bit != 0, Act::Parts(Parts(parts.0 ^ bit)));
                }
            }
            if parts.valid() {
                let cells = l.a.cut_top(54.0).inset(0.0, 9.0).columns(2, 8.0);
                if !l.dry {
                    for ((name, detail, action), r) in [
                        ("Export", "Create a .vela file for another PC", Action::Export),
                        ("Import", "Review and confirm before replacing settings", Action::Import),
                    ].into_iter().zip(cells) {
                        l.ui.button(r, None, tr(name), Kind::Normal, Act::Transfer(action)).detail = tr(detail).into();
                    }
                }
            } else {
                l.note(tr("Select at least one group"));
            }
            l.note(tr("Only selected groups in the file will be applied. Restore uses all groups."));
            l.section(tr("On this PC"));
            if st.has_backup {
                l.button(tr("Previous settings"), tr("Go back to the last saved configuration"), tr("Restore"), Act::Transfer(Action::Restore));
            } else {
                l.note(tr("Before importing, Vela saves your current settings. You can restore them here."));
            }
            l.section(tr("What is included"));
            l.note(tr("Clipboard, history, calendar links and AI accounts stay on this PC. The file may contain names, paths and your city. Keep it private."));
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, codes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("Web searches open in your browser. Weather, calendars and GitHub use the network when configured."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::Ai | Page::About => {
            l.section(smooth_core::APP);
            l.button(&format!("{} {}", tr("Version"), Version::own()), "Vela Shell · Smooth + WinRust", tr("What's new"), Act::Open(What::Update));
            l.toggle(tr("Automatic updates"), tr("Install signed stable releases from GitHub"), cfg.general.updates, |c| c.general.updates ^= true);
            if cfg.general.updates {
                l.toggle(tr("Direct download fallback"), tr("Use signed releases if the GitHub API is unavailable"), cfg.general.direct_updates, |c| c.general.direct_updates ^= true);
            }
            l.button("GitHub", "montsriq/vela-shell", tr("Open"), Act::Url("https://github.com/montsriq/vela-shell/releases".into()));
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

fn tool_rows(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg.tools;
    let inventory = &st.tools;
    if !inventory.ready {
        l.note(tr("Checking available apps…"));
        return;
    }
    l.section(tr("Start"));
    let file_manager = tools::FILES.route(cfg, inventory).unwrap_or(FileManager::Windows);
    let status = if cfg.files != file_manager {
        tr("Selected app unavailable")
    } else {
        tr("Start menu only")
    };
    let mut choices: Vec<Pick> = Vec::new();
    for &provider in FileManager::ALL {
        let available = match provider {
            FileManager::WinRust => inventory.available.contains(tools::FILES.key),
            FileManager::Arke => inventory.arke,
            FileManager::Windows => true,
        };
        if available {
            choices.push((tools::label(provider), provider == file_manager, Rc::new(move |c| c.tools.files = provider)));
        }
    }
    if choices.len() > 1 {
        l.pick(tr("File manager"), status, &choices);
    } else {
        l.row(tr("File manager"), "Windows", 0.0);
    }
    let columns = if l.a.w >= 540.0 { 2 } else { 1 };
    for (i, row) in tools::ALL[1..].chunks(columns).enumerate() {
        if i * columns == 2 {
            l.section(tr("Search"));
        }
        let cells = l.a.cut_top(62.0).columns(columns, 8.0);
        for (&tool, a) in row.iter().zip(cells) {
            let mut cell = List { ui: l.ui, a, dry: l.dry };
            if inventory.available.contains(tool.key) {
                let on = !cfg.disabled.contains(tool.key);
                let detail = tool.route(cfg, inventory).map(tools::label).unwrap_or_else(|| tr("Off"));
                cell.switch(tool.name(), detail, on, Act::Set(Rc::new(move |c| {
                    if on {
                        c.tools.disabled.insert(tool.key.into());
                    } else {
                        c.tools.disabled.remove(tool.key);
                    }
                })));
            } else {
                cell.row(tool.name(), tr("Not included in this build"), 0.0);
            }
        }
    }
    if inventory.frame {
        l.button("Frame Rust", tr("Live wallpapers"), tr("Wallpaper"), Act::Open(What::Settings(Page::Wallpaper)));
    }
}

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 321.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}
