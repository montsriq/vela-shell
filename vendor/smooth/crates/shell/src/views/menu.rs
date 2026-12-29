//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 12.0;
const PAD: f32 = 8.0;
const INSET: f32 = 12.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    match m {
        Menu::Layouts(target, layouts) => layouts.iter().map(|(id, name)| {
            i(if *id == st.layout_id { g::CHECK } else { g::KEYBOARD }, name, Act::Layout(*target, *id))
        }).collect(),
        Menu::PinGroup(n) => st.tasks.iter().filter(|t| t.pinned && st.group_id(&t.id) == Some(*n))
            .map(|t| i(g::WINDOW, &st.app_name(&t.id), Act::App(t.id.clone()))).collect(),
        Menu::DockOptions(id) => {
            let mut v = vec![];
            let mark = |on| if on { g::CHECK } else { g::FOLDER };
            if st.cfg.bar.groups && st.pins().contains(id) {
                for n in 0..=3 {
                    let key = id.clone();
                    let name = if n == 0 { tr("Outside groups").into() } else { format!("{} {n}", tr("Group")) };
                    v.push(i(mark(st.group_id(id).unwrap_or(0) == n), &name, Act::Set(std::rc::Rc::new(move |c| {
                        if n == 0 { c.bar.group.remove(&key); } else { c.bar.group.insert(key.clone(), n); }
                    }))));
                }
            }
            if st.cfg.bar.per_app_hide {
                if !v.is_empty() { v.push(None); }
                for (value, label) in [(None, tr("Use bar settings")), (Some(true), tr("Hide while active")), (Some(false), tr("Keep visible"))] {
                    let key = id.clone();
                    let icon = if st.cfg.bar.hide_for.get(id).copied() == value { g::CHECK } else { g::SCREEN };
                    v.push(i(icon, label, Act::Set(std::rc::Rc::new(move |c| {
                        if let Some(hide) = value { c.bar.hide_for.insert(key.clone(), hide); } else { c.bar.hide_for.remove(&key); }
                    }))));
                }
            }
            v
        }
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if st.cfg.bar.move_next && st.next_display(id, monitor).is_some() {
                v.push(i(g::SCREEN, tr("Move to next display"), Act::NextDisplay(id.clone())));
            }
            if st.cfg.bar.per_app_hide || st.cfg.bar.groups && t.is_some_and(|t| t.pinned) {
                v.push(i(g::APPS, tr("Dock actions"), Act::Open(What::Menu(Menu::DockOptions(id.clone())))));
            }
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Space(name,n) => {
            let mut v = vec![];
            if *n == st.space_displays.len() {
                v.push(i(g::RESTART,tr("Replace with current layout"),Act::SaveSpace(Some(name.clone()))));
            }
            v.push(bad(g::DELETE,tr("Delete"),Act::Open(What::Menu(Menu::DeleteSpace(name.clone(),*n)))));
            v
        }
        Menu::DeleteSpace(name,n) => {
            let (name,n) = (name.clone(), *n);
            let remove = Act::Set(std::rc::Rc::new(move |c| c.spaces.layouts.retain(|p| p.name != name || p.screens != n)));
            vec![i(QUESTION,tr("Delete this layout?"),Act::None),None,bad(g::DELETE,tr("Delete"),remove),i(g::CLOSE,tr("Cancel"),Act::None)]
        }
        Menu::Bar => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Smooth"), Act::Open(What::Update)), None];
            }
            if !st.cfg.spaces.disabled {
                for p in st.cfg.spaces.layouts.iter().filter(|p| p.screens == st.space_displays.len()).take(5) {
                    v.push(i(g::WINDOW,&p.name,Act::ApplySpace(p.name.clone())));
                }
                v.push(i(g::SCREEN,tr("Workspaces"),Act::Open(What::Settings(Page::Spaces))));
                v.push(None);
            }
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                None,
                i(g::SPEED, crate::tools::TASKS.name(), Act::Tool(crate::tools::TASKS)),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let v = items(st, ctx.monitor, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    (w.ceil() + 2.0 * (PAD + INSET) + 28.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 2.0 * PAD)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(PAD, PAD);
    for i in items(ui.st, ui.ctx.monitor, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + INSET, r.cy() - 0.5, r.w - 2.0 * INSET, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(INSET, 0.0), 13.0, 600, c.text);
            continue;
        }
        let s = ui.spot(r, &i.label, 11.0, i.act);
        if let Act::App(id) = &s.act {
            s.alt = Act::Open(What::Menu(Menu::App(id.clone())));
        }
        let mut q = r.inset(INSET, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        ui.p.icon(i.glyph, q.cut_left(16.0), 14.0, if i.bad { c.bad } else { c.dim });
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}
