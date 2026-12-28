use super::*;

// Один идентификатор для разных профилей одного приложения и локальных карточек MAX.
pub(super) fn applications(l: &mut List) {
    let st = l.ui.st;
    let a = &st.cfg.alerts;
    let mut apps = std::collections::BTreeMap::new();
    for raw in a.banner_apps.iter().chain(&a.muted).chain(&a.no_badge).chain(&a.private) {
        let id = st.notification_source(raw, "");
        apps.entry(id.clone()).or_insert_with(|| st.app_name(&id));
    }
    if a.max_popup { apps.insert(st.notification_source(MAX_LOCAL, "MAX"), "MAX".into()); }
    for n in &st.notes {
        let id = st.sender(n);
        let name = if n.app.is_empty() { st.app_name(&id) } else { n.app.clone() };
        apps.insert(id, name);
    }
    let mut apps: Vec<_> = apps.into_iter().filter(|(id, _)| !id.is_empty()).collect();
    if apps.is_empty() { l.note(tr("Apps appear here after their first notification.")); return; }
    apps.sort_by_cached_key(|(_, name)| name.to_lowercase());
    l.note(tr("These switches affect Vela only. Windows keeps sound and history."));
    let labels = [tr("Card"), tr("Badge"), tr("Text")];
    let col = 104.0;
    for (id, name) in apps {
        let Some(mut row) = l.row(&name, "", 3.0 * col) else { continue };
        for (i, ids) in [&a.muted, &a.no_badge, &a.private].into_iter().enumerate().rev() {
            let r = row.cut_right(col);
            let aliases: Vec<_> = ids.iter().filter(|key| st.notification_source(key, "") == id).cloned().collect();
            let on = aliases.is_empty();
            let key = id.clone();
            let change = Act::Set(Rc::new(move |cfg| {
                let a = &mut cfg.alerts;
                let list = match i { 0 => &mut a.muted, 1 => &mut a.no_badge, _ => &mut a.private };
                if on { list.push(key.clone()); } else { list.retain(|v| !aliases.contains(v)); }
            }));
            let kind = if on { Kind::Normal } else { Kind::Quiet };
            let spot = l.ui.button(r.center(col - 6.0, 32.0), on.then_some(g::CHECK), labels[i], kind, change);
            spot.role = Role::Toggle(on);
            spot.detail = name.clone();
        }
    }
}
