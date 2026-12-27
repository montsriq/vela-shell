use super::*;
use crate::background::{Action, Command};
use smooth_platform::util;

fn image(ui: &Ui, path: &str, r: Rect) {
    if !ui.p.sees(r) { return; }
    if let Some(b) = ui.st.icon(&format!("wall:{path}")) {
        ui.p.image(&b, r, 12.0, 1.0);
    } else {
        ui.p.fill(r, 12.0, ui.c.well);
        ui.p.icon(g::PICTURE, r, 16.0, ui.c.faint);
    }
}

fn live(l: &mut List) {
    let st = l.ui.st;
    let panel = &st.background;
    if !st.tools.frame && panel.grass.is_none() { return; }
    l.section(tr("Live wallpapers"));
    if st.tools.frame {
        let r = l.a.cut_top(62.0).inset(0.0, 3.0);
        if !l.dry {
            let ui = &mut l.ui;
            ui.p.fill(r, ROW_RADIUS, ui.c.card);
            let mut q = r.inset(ROW_PAD, 0.0);
            let open = q.cut_right(106.0).center(106.0, 32.0);
            if let Some(path) = crate::tools::frame() {
                ui.button(open, None, tr("Library"), Kind::Normal, Act::Url(path.to_string_lossy().into_owned())).detail = "Frame Rust".into();
            }
            if panel.controls {
                for (glyph, name, cmd) in [
                    (g::NEXT, "Next", Command::Next),
                    (g::VOLUME[2], "Sound", Command::Sound),
                    (g::PAUSE, "Pause or resume", Command::Pause),
                ] {
                    let label = tr(name);
                    let w = ui.p.measure(label, 13.0, 600) + 46.0;
                    let a = q.cut_right(w + 6.0).center(w, 32.0);
                    let hint = match cmd { Command::Next => "Next wallpaper", Command::Sound => "Toggle sound", Command::Pause => name };
                    ui.button(a, Some(glyph), label, Kind::Quiet, Act::Background(Action::Frame(cmd))).detail = format!("Frame Rust · {}", tr(hint));
                }
            }
            ui.text("Frame Rust", q, 13.5, 600, ui.c.text);
        }
        if !panel.controls && !panel.busy { l.note(tr("Open Frame Rust and enable global shortcuts")); }
    }
    if let Some(folder) = &panel.grass {
        let r = l.a.cut_top(106.0).inset(0.0, 3.0);
        if !l.dry {
            let ui = &mut l.ui;
            ui.p.fill(r, ROW_RADIUS, ui.c.card);
            let mut q = r.inset(8.0, 8.0);
            let preview = q.cut_left(148.0);
            image(ui, &format!(r"{folder}\preview.jpg"), preview);
            q.cut_left(14.0);
            q.cut_right(8.0);
            let label = tr("Open folder");
            let w = ui.p.measure(label, 13.0, 600) + 32.0;
            let open = q.cut_right(w).center(w, 32.0);
            ui.button(open, None, label, Kind::Normal, Act::Url(folder.clone())).detail = tr("Wavy Grass").into();
            q.cut_right(8.0);
            q.cut_top(10.0);
            ui.text(tr("Wavy Grass"), q.cut_top(24.0), 14.0, 600, ui.c.text);
            ui.para(tr("Import this folder into Frame Rust"), q, 12.0, ui.c.dim);
        }
    }
}

pub(super) fn draw(l: &mut List) {
    live(l);
    let st = l.ui.st;
    let panel = &st.background;
    l.section(tr("Windows background"));
    if panel.busy {
        l.note(tr("Loading…"));
    } else if let Some(display) = panel.current() {
        if panel.controls {
            l.note(tr("Live wallpapers cover this picture until you close them in Frame Rust."));
        }
        if panel.displays.len() > 1 {
            let r = l.a.cut_top(44.0).inset(0.0, 5.0);
            if !l.dry {
                let items: Vec<_> = panel.displays.iter().enumerate().map(|(i, d)| {
                    (d.name.clone(), i == panel.index, Act::Background(Action::Select(i)))
                }).collect();
                l.ui.segments(r, &items);
            }
        }
        let path = panel.preview.as_ref().unwrap_or(&display.file);
        let r = l.a.cut_top(80.0).inset(0.0, 3.0);
        if !l.dry {
            let ui = &mut l.ui;
            ui.p.fill(r, ROW_RADIUS, ui.c.card);
            let mut q = r.inset(8.0, 8.0);
            image(ui, path, q.cut_left(104.0));
            q.cut_left(14.0);
            q.cut_right(8.0);
            let action = if *path != display.file {
                Some(("Apply", Action::Apply, Kind::Primary))
            } else {
                panel.previous().map(|_| ("Restore", Action::Undo, Kind::Normal))
            };
            for (name, action, kind) in action.into_iter().chain([("Choose file", Action::Browse, Kind::Normal)]) {
                let label = tr(name);
                let w = ui.p.measure(label, 13.0, 600) + 32.0;
                let b = q.cut_right(w).center(w, 32.0);
                ui.button(b, None, label, kind, Act::Background(action)).detail = display.name.clone();
                q.cut_right(8.0);
            }
            q.cut_top(7.0);
            let title = if *path == display.file { tr("Current picture") } else { tr("Preview") };
            ui.text(title, q.cut_top(22.0), 13.5, 600, ui.c.text);
            let cached = std::path::Path::new(path).parent().is_some_and(smooth_platform::wallpaper::frame_cache);
            let name = if cached { "Frame Rust".into() } else { util::file_stem(path) };
            ui.text(&name, q, 12.0, 400, ui.c.dim);
        }
        for row in st.wallpapers.chunks(4) {
            let a = l.a.cut_top(92.0).inset(0.0, 5.0);
            if l.dry { continue; }
            for (p, r) in row.iter().zip(a.columns(4, 10.0)) {
                image(l.ui, p, r);
                let active = p == path;
                if active { l.ui.p.stroke(r, 12.0, 2.0, l.ui.c.accent); }
                l.ui.spot(r, &util::file_stem(p), 12.0, Act::Background(Action::Preview(p.clone()))).role = Role::Radio(active);
            }
        }
    } else {
        l.note(tr("Use Windows settings for a slideshow or a picture spanning displays."));
    }
    l.button(tr("Windows settings"), "", tr("Open"), Act::Url("ms-settings:personalization-background".into()));
}
