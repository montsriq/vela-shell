//! Одна дополнительная область справа. Фоновые события не меняют выбранную карточку.
use super::*;
use smooth_platform::audio::Sound;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brief {
    Layout,
    Done,
    Timer,
    Headphones,
    Output,
}

impl Brief {
    pub fn audio(old: &Sound, new: &Sound) -> Option<Self> {
        if old.device.is_empty() || new.device.is_empty() || old.device == new.device { return None; }
        Some(if new.devices.iter().any(|d| d.id == new.device && d.headphones) { Self::Headphones } else { Self::Output })
    }

    pub fn completed(old: Option<&Status>, new: Option<&Status>) -> bool {
        old.is_some_and(|s| s.count > 0) && new.is_some_and(|s| s.stage == "завершил" && s.count == 0)
    }

    pub fn enabled(self, st: &State) -> bool {
        if self == Self::Layout { st.cfg.general.layout_island } else { st.cfg.general.top_briefs }
    }

    pub fn label(self, st: &State) -> &str {
        match self {
            Self::Layout => &st.layout_tag,
            Self::Done => tr("Codex finished"),
            Self::Timer => tr("Time is up"),
            Self::Headphones => tr("Headphones connected"),
            Self::Output => tr("Audio output changed"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Extra {
    None,
    Player,
    Timer,
    Codex,
    Alert(Brief),
    Drop,
    Shelf,
}

pub fn extra(st: &State) -> Extra {
    let g = &st.cfg.general;
    if g.top_shelf && st.shelf.over { return Extra::Drop; }
    if g.top_shelf && !st.shelf.files.is_empty() { return Extra::Shelf; }
    let main = preferred(st);
    if st.codex.as_ref().is_some_and(|s| s.stage == "ждёт подтверждения") {
        if g.top_secondary && main != Card::Codex { return Extra::Codex; }
    } else if let Some(b) = st.brief.filter(|b| b.enabled(st) && !(*b == Brief::Done && main == Card::Codex)) {
        return Extra::Alert(b);
    }
    if !g.top_secondary { return Extra::None; }
    if main != Card::Media && st.track.as_ref().is_some_and(|t| t.playing) {
        Extra::Player
    } else if main != Card::Time && st.timer.is_some() {
        Extra::Timer
    } else if main != Card::Codex && st.codex.as_ref().is_some_and(|s| s.count > 0) {
        Extra::Codex
    } else {
        Extra::None
    }
}

impl Extra {
    pub fn width(self) -> f32 {
        match self {
            Self::None => 0.0,
            Self::Player => 76.0,
            Self::Timer => 98.0,
            Self::Codex => 50.0,
            Self::Alert(Brief::Layout) => 70.0,
            Self::Alert(Brief::Timer | Brief::Done) => 144.0,
            Self::Alert(_) => 198.0,
            Self::Drop => 170.0,
            Self::Shelf => 66.0,
        }
    }

    pub fn draw(self, ui: &mut Ui, mut a: Rect) {
        if self == Self::None { return; }
        let (st, c) = (ui.st, ui.c);
        ui.p.fill(a.cut_left(1.0).center(1.0, 16.0), 0.5, c.line);
        a.cut_left(8.0);
        match self {
            Self::Player => {
                let cover = a.cut_left(32.0);
                draw_cover(ui, cover.center(24.0, 24.0));
                ui.spot(cover, tr("Music"), 12.0, Act::Card(Card::Media));
                let pause = a.center(32.0, 32.0);
                ui.p.icon(g::PAUSE, pause, 15.0, c.text);
                ui.spot(pause, tr("Pause"), 16.0, Act::Media(smooth_platform::media::Cmd::Toggle));
            }
            Self::Timer => {
                let Some(t) = &st.timer else { return };
                let time = countdown(t.left().as_secs_f32().ceil() as i64);
                ui.spot(a, &format!("{} {time}", tr("Timer")), 14.0, Act::Card(Card::Time));
                ui.p.icon(if t.paused.is_some() { g::PAUSE } else { g::TIMER }, a.cut_left(20.0), 14.0, c.accent);
                ui.right(&time, a, 12.5, 600, c.text);
            }
            Self::Codex => {
                let Some(s) = &st.codex else { return };
                symbol(ui, s, a);
                let label = format!("Codex · {}", s.stage);
                let spot = ui.spot(a, &label, 16.0, Act::Card(Card::Codex));
                spot.tip = Some(label);
            }
            Self::Shelf => shelf(ui, a, false),
            Self::Drop | Self::Alert(_) => {
                let (glyph, label) = match self {
                    Self::Alert(b) => (match b {
                        Brief::Done => g::CHECK,
                        Brief::Timer => g::TIMER,
                        Brief::Layout => g::KEYBOARD,
                        _ => g::HEADPHONES,
                    }, b.label(st)),
                    _ => (g::FOLDER, tr("Drop files here")),
                };
                ui.p.icon(glyph, a.cut_left(22.0), 15.0, c.accent);
                a.cut_left(4.0);
                ui.text(label, a, 12.5, 600, c.text);
            }
            Self::None => {}
        }
    }
}

pub fn shelf(ui: &mut Ui, mut r: Rect, open: bool) {
    let (st, c) = (ui.st, ui.c);
    let count = st.shelf.files.len();
    if open {
        ui.p.fill(r, 12.0, c.well);
        r = r.inset(6.0, 0.0);
        if count > 0 {
            ui.icon_button(r.cut_right(36.0).center(34.0, 34.0), g::CLOSE, tr("Clear shelf"), Act::ClearShelf);
        }
    }
    if count > 0 {
        let label = format!("{} · {count}", tr("File shelf"));
        let spot = ui.spot(r, &label, 12.0, Act::Shelf);
        spot.tip = Some(tr("Drag to copy files").into());
    }
    ui.p.icon(g::FOLDER, r.cut_left(if open { 34.0 } else { 23.0 }), 16.0, c.accent);
    if open {
        let label = if st.shelf.over {
            tr("Drop files here")
        } else {
            st.shelf.files.first().and_then(|f| f.rsplit(['/', '\\']).next()).filter(|s| !s.is_empty()).unwrap_or(tr("Drag to copy files"))
        };
        let mut name = r;
        name.cut_right(60.0);
        ui.text(label, name, 13.0, 600, c.text);
    }
    if count > 0 { ui.right(&count.to_string(), r, 13.0, 600, c.text); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_startup_or_duplicate_alerts() {
        let empty = Sound::default();
        let speakers = Sound { device: "a".into(), ..Default::default() };
        let mut phones = Sound { device: "b".into(), ..Default::default() };
        assert_eq!(Brief::audio(&empty, &speakers), None);
        assert_eq!(Brief::audio(&speakers, &speakers), None);
        assert_eq!(Brief::audio(&speakers, &phones), Some(Brief::Output));
        phones.devices.push(smooth_platform::audio::Device { id: "b".into(), headphones: true, ..Default::default() });
        assert_eq!(Brief::audio(&speakers, &phones), Some(Brief::Headphones));
        let done = Status { stage: "завершил".into(), title: String::new(), started: 0, count: 0, ..Default::default() };
        let running = Status { stage: "думает".into(), count: 1, ..done.clone() };
        assert!(Brief::completed(Some(&running), Some(&done)));
        assert!(!Brief::completed(None, Some(&done)));
        assert!(!Brief::completed(Some(&done), Some(&done)));
        assert!(!Brief::completed(Some(&running), None));
    }
}
