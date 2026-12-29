use super::*;

struct Item {
    glyph: char,
    label: String,
    detail: String,
    act: Act,
}

fn items(st: &State, compact: bool) -> Vec<Item> {
    let g = &st.cfg.general;
    let mut list = Vec::new();
    if g.top_mic {
        if let (Some(id), Some(start)) = (st.in_use.microphone.first(), st.mic_since) {
            let name = if st.presenting { tr("Microphone").into() } else { source(&st.app_name(id)).to_owned() };
            list.push(Item { glyph: g::MIC, label: name, detail: countdown(start.elapsed().as_secs() as i64), act: Act::Open(What::Quick(Quick::Main)) });
        }
    }
    if g.top_downloads {
        let pct = st.wins.iter().filter(|w| w.title.contains('%')).filter_map(|w| crate::dock::progress(&w.title)).find(|x| x.1);
        let detail = match (pct, st.download_bytes) {
            (Some((v,_)), _) => Some(format!("{v}%")),
            (_, 0) => None,
            (_, b) if b < 1024 * 1024 => Some(format!("{} KB", b.div_ceil(1024))),
            (_, b) if b < 1024 * 1024 * 1024 => Some(format!("{:.1} MB", b as f64 / 1048576.0)),
            (_, b) => Some(format!("{:.1} GB", b as f64 / 1073741824.0)),
        };
        if let Some(detail) = detail {
            list.push(Item { glyph: g::DOWNLOAD, label: tr("Active downloads").into(), detail, act: Act::Url("shell:Downloads".into()) });
        }
    }
    if g.top_tasks && !st.presenting {
        if let Some((i,t)) = st.todos.iter().enumerate().find(|(_,t)| t.pinned && !t.done) {
            list.push(Item { glyph: g::PIN, label: t.text.clone(), detail: String::new(), act: Act::PinTodo(i) });
        }
        if let Some((i,e)) = st.own.iter().enumerate().find(|(_,e)| e.pinned && (e.start >= st.now || minutes(e.start) == 0 && e.start >= st.today().at(0))) {
            let when = if minutes(e.start) == 0 { tr("All day").into() } else { st.clock(minutes(e.start)) };
            list.push(Item { glyph: g::CALENDAR, label: e.title.clone(), detail: when, act: Act::PinReminder(i) });
        }
    }
    if g.top_devices {
        for d in st.net.devices.iter().filter(|d| d.connected).take(2) {
            let detail = d.battery.map(|b| format!("{b}%")).unwrap_or_default();
            let name = if st.presenting { "Bluetooth".into() } else { d.name.clone() };
            list.push(Item { glyph: g::BLUETOOTH, label: name, detail, act: Act::Open(What::Quick(Quick::Bluetooth)) });
        }
    }
    if !g.top_stack { list.truncate(1); } else if compact { list.truncate(3); }
    list
}

pub fn width(st: &State) -> f32 {
    let list = items(st, true);
    if list.is_empty() { 0.0 } else { 8.0 + 26.0 * list.len() as f32 }
}

pub fn height(st: &State) -> f32 {
    items(st, false).len().div_ceil(2) as f32 * 40.0
}

pub fn compact(ui: &mut Ui, mut r: Rect) {
    if r.w <= 0.0 { return; }
    r.cut_left(8.0);
    for item in items(ui.st, true) {
        let button = r.cut_left(26.0).center(26.0, 30.0);
        ui.p.icon(item.glyph, button, 14.0, if item.glyph == g::MIC { ui.c.warn } else { ui.c.accent });
        let name = format!("{} {}", item.label, item.detail);
        ui.spot(button, &name, 12.0, Act::Card(Card::Time)).tip = Some(name.clone());
    }
}

pub fn expanded(ui: &mut Ui, area: &mut Rect) {
    let list = items(ui.st, false);
    if list.is_empty() { return; }
    let mut r = area.cut_bottom(list.len().div_ceil(2) as f32 * 40.0);
    r.cut_top(6.0);
    for row in list.chunks(2) {
        for (item, button) in row.iter().zip(r.cut_top(34.0).columns(row.len(), 8.0)) {
            ui.p.fill(button, 11.0, ui.c.well);
            let mut slot = button.inset(10.0, 0.0);
            let pin = matches!(item.act, Act::PinTodo(_) | Act::PinReminder(_));
            ui.p.icon(item.glyph, slot.cut_left(22.0), 14.0, if item.glyph == g::MIC { ui.c.warn } else { ui.c.accent });
            if !item.detail.is_empty() {
                let w = ui.p.measure(&item.detail, 12.5, 600) + 10.0;
                ui.right(&item.detail, slot.cut_right(w), 12.5, 600, ui.c.text);
            }
            ui.text(&item.label, slot, 12.5, 400, ui.c.text);
            let mut name = format!("{} {}", item.label, item.detail);
            if pin { name = format!("{} · {name}", tr("Unpin")); }
            ui.spot(button, &name, 11.0, item.act.clone()).tip = Some(name.clone());
        }
        r.cut_top(6.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strip_is_optional_and_respects_presentation_and_completion() {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark:true,transparency:true,animations:true,h24:true,polish:false,accent:None });
        st.download_bytes = 9000;
        st.todos.push(smooth_core::store::Todo { pinned:true, text:"test".into(), done:false, day:st.today() });
        st.net.devices.push(smooth_platform::net::Bluetooth { name:"B".into(), connected:true, battery:Some(80) });
        st.cfg.general.top_tasks = false;
        assert_eq!(width(&st), 0.0);
        st.cfg.general.top_tasks = true;
        st.cfg.general.top_devices = true;
        st.cfg.general.top_downloads = true;
        assert_eq!(height(&st), 80.0);
        assert_eq!(items(&st,true).len(), 3);
        st.cfg.general.top_stack = false;
        assert_eq!(items(&st,true).len(), 1);
        st.cfg.general.top_stack = true;
        st.presenting = true;
        assert_eq!(height(&st), 40.0);
        st.presenting = false;
        st.todos[0].done = true;
        assert_eq!(height(&st), 40.0);
        assert_eq!(cycle(&st, 4), preferred(&st));
    }
}
