use super::*;
use smooth_core::spaces::Layout;

fn preview(ui: &mut Ui, mut a: Rect, p: &Layout) {
    for n in 0..p.screens.min(3) {
        let r = a.cut_left(42.).center(38.,24.);
        ui.p.stroke(r,4.,1.,ui.c.dim);
        let work = r.inset(3.,3.);
        for s in p.slots.iter().filter(|s| s.screen == n).take(4) {
            let b = s.bounds(rect(0.,0.,1600.,900.));
            let q = rect(work.x+b.x/1600.*work.w,work.y+b.y/900.*work.h,b.w/1600.*work.w,b.h/900.*work.h);
            ui.p.fill(q.inset(0.5,0.5),2.,ui.c.accent.alpha(0.55));
        }
    }
}

pub(super) fn draw(l: &mut List) {
    let st = l.ui.st;
    let s = &st.cfg.spaces;
    let count = st.space_displays.len();
    let displays = |n: usize| smooth_core::i18n::plural(n as u64,"display","displays",["ekran","ekrany","ekranów"]);
    l.toggle(tr("Workspaces"), tr("Quick access from the bar menu"), !s.disabled, |c| c.spaces.disabled ^= true);
    if s.disabled { return; }
    l.toggle(tr("Launch missing apps"), tr("Only apps in the Windows catalog"), s.launch, |c| c.spaces.launch ^= true);
    l.toggle(tr("Place new windows"), tr("Fill vacant spots after applying a layout"), s.follow, |c| c.spaces.follow ^= true);

    l.section(&format!("{}  ·  {}",tr("Current layout"),displays(count)));
    if let Some(mut q) = l.row(tr("New workspace"),tr("Visible windows only"),334.) {
        let label = tr("Save layout");
        let w = l.ui.p.measure(label,13.,600) + 32.;
        let save = q.cut_right(w).center(w,34.);
        q.cut_right(8.);
        let field = q.cut_right(326.-w);
        l.ui.field(field.center(field.w,34.),Field::Space,tr("Workspace name"),None,13.);
        l.ui.button(save,None,label,Kind::Primary,Act::SaveSpace(None));
    }
    if s.layouts.is_empty() {
        l.note(tr("Arrange your windows, enter a name and save. Use the same name on a laptop for a separate layout."));
        return;
    }
    for here in [true,false] {
        let mut rows = s.layouts.iter().filter(|p| (p.screens == count) == here).peekable();
        if rows.peek().is_none() { continue; }
        l.section(if here { tr("Saved layouts") } else { tr("Other display setups") });
        for p in rows {
            let mut names = vec![];
            for slot in &p.slots {
                let name = st.app_name(&slot.app);
                if !names.contains(&name) { names.push(name); }
            }
            let sub = format!("{} · {}",displays(p.screens),names.join(", "));
            let icons = 42. * p.screens.min(3) as f32;
            let w = l.ui.p.measure(tr("Apply"),13.,600) + 32.;
            if let Some(mut q) = l.row(&p.name,&sub,icons+if here { w+54. } else { 42. }) {
                let menu = Act::Open(What::Menu(Menu::Space(p.name.clone(),p.screens)));
                l.ui.icon_button(q.cut_right(36.).center(32.,32.),g::MORE,tr("Layout options"),menu).detail = p.name.clone();
                q.cut_right(6.);
                if here {
                    l.ui.button(q.cut_right(w).center(w,34.),None,tr("Apply"),Kind::Normal,Act::ApplySpace(p.name.clone())).detail = p.name.clone();
                    q.cut_right(12.);
                }
                preview(l.ui,q.cut_right(icons),p);
            }
        }
    }
}
