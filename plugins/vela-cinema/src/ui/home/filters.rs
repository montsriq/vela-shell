use crate::catalog::{countries, normalized, Filters, Library, Title};
use crate::sites::SERVICES;
use std::collections::{BTreeMap, BTreeSet};

pub fn label(lib: &Library, field: usize) -> String {
    caption(&lib.filters, field)
}

pub fn choices(lib: &Library, field: usize) -> Vec<String> {
    options(&lib.entries, &lib.filters, field)
}

pub fn selected(lib: &Library, field: usize) -> usize {
    position(&lib.entries, &lib.filters, field)
}

pub fn choose(lib: &mut Library, field: usize, index: usize) {
    pick(&lib.entries, &mut lib.filters, field, index);
}

fn sorts() -> [&'static str; 5] {
    [t!("По умолчанию", "Default"), t!("Сначала новые", "Newest first"),
        t!("По КП", "Kinopoisk"), t!("По IMDb", "IMDb"), t!("По названию", "Title")]
}

fn rating(field: usize, min: u8) -> String {
    let name = if field == 2 { t!("КП", "KP") } else { "IMDb" };
    if min == 0 { name.into() } else { tf!("{name} от {min}", "{name} {min}+") }
}

fn caption(f: &Filters, field: usize) -> String {
    match field {
        0 if !f.genre.is_empty() => f.genre.clone(),
        0 => t!("Жанр", "Genre").into(),
        1 if f.year != 0 => f.year.to_string(),
        1 => t!("Год", "Year").into(),
        2 => rating(2, f.kp),
        3 => rating(3, f.imdb),
        4 if !f.country.is_empty() => f.country.clone(),
        4 => t!("Страна", "Country").into(),
        5 => f.source.and_then(|i| SERVICES.get(i)).map_or(t!("Источник", "Source"), |s| s.name).into(),
        6 => sorts().get(f.sort).copied().unwrap_or(sorts()[0]).into(),
        _ => String::new(),
    }
}

fn options(entries: &[Title], f: &Filters, field: usize) -> Vec<String> {
    let all = match field {
        0 => t!("Все жанры", "All genres"),
        1 => t!("Все годы", "All years"),
        2 | 3 => t!("Любой рейтинг", "Any rating"),
        4 => t!("Все страны", "All countries"),
        5 => t!("Все источники", "All sources"),
        6 => return sorts().map(String::from).into(),
        _ => return Vec::new(),
    };
    let mut rows = vec![all.to_owned()];
    match field {
        0 | 4 => {
            let mut names = BTreeMap::new();
            let mut add = |name: &str| {
                let name = name.trim();
                if !name.is_empty() { names.entry(normalized(name)).or_insert_with(|| name.to_owned()); }
            };
            // Сохраняем выбранный пункт при смене выдачи или загрузке следующей страницы.
            if field == 0 {
                add(&f.genre);
                for g in entries.iter().flat_map(|t| &t.info.genres) { add(g); }
            } else {
                add(&f.country);
                for c in entries.iter().flat_map(|t| countries(&t.info.country)) { add(c); }
            }
            rows.extend(names.into_values());
        }
        1 => {
            let years: BTreeSet<_> = entries.iter().map(|t| t.info.year).chain([f.year]).filter(|&y| y != 0).collect();
            rows.extend(years.into_iter().rev().map(|year| year.to_string()));
        }
        2 | 3 => rows.extend((1..=10).map(|min| rating(field, min))),
        5 => rows.extend(SERVICES.iter().map(|s| s.name.to_owned())),
        _ => {}
    }
    rows
}

fn position(entries: &[Title], f: &Filters, field: usize) -> usize {
    match field {
        2 => f.kp.into(),
        3 => f.imdb.into(),
        5 => f.source.map_or(0, |i| i + 1),
        6 => f.sort,
        _ => {
            let current = caption(f, field);
            options(entries, f, field).iter().position(|v| *v == current).unwrap_or(0)
        }
    }
}

fn pick(entries: &[Title], f: &mut Filters, field: usize, index: usize) {
    let rows = options(entries, f, field);
    let Some(row) = rows.get(index) else { return };
    let value = if index == 0 { "" } else { row.as_str() };
    match field {
        0 => f.genre = value.to_owned(),
        1 => f.year = value.parse().unwrap_or_default(),
        2 => f.kp = index as u8,
        3 => f.imdb = index as u8,
        4 => f.country = value.to_owned(),
        5 => f.source = index.checked_sub(1),
        6 => f.sort = index,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Entry;

    #[test]
    fn facets_ignore_case_and_keep_a_choice_missing_from_the_new_results() {
        let entries = [
            Title::new(Entry { year: 2020, genres: vec!["Драма".into(), "Комедия".into()],
                country: "Япония / Канада".into(), ..Entry::default() }),
            Title::new(Entry { year: 2023, genres: vec!["драма".into()],
                country: "США, КАНАДА".into(), ..Entry::default() }),
            Title::new(Entry::default()),
        ];
        let f = Filters { year: 2021, genre: "Боевик".into(), ..Filters::default() };
        assert_eq!(options(&entries, &f, 0), ["Все жанры", "Боевик", "Драма", "Комедия"]);
        assert_eq!(options(&entries, &f, 1), ["Все годы", "2023", "2021", "2020"]);
        assert_eq!(options(&entries, &f, 4), ["Все страны", "Канада", "США", "Япония"]);
    }

    #[test]
    fn choices_round_trip_and_reset_without_changing_the_tab() {
        let entries = [Title::new(Entry { year: 2024, genres: vec!["Комедия".into()],
            country: "Италия".into(), ..Entry::default() })];
        let original = Filters { tab: 2, ..Filters::default() };
        let mut f = original.clone();
        for field in 0..=6 {
            let rows = options(&entries, &f, field);
            for (i, row) in rows.iter().enumerate().skip(1) {
                pick(&entries, &mut f, field, i);
                assert_eq!(&caption(&f, field), row);
                assert_eq!(position(&entries, &f, field), i);
            }
            pick(&entries, &mut f, field, 0);
            assert!(f == original);
        }
        assert_eq!(caption(&f, 2), "КП");
        assert_eq!(caption(&f, 3), "IMDb");
        f.kp = 7;
        f.imdb = 8;
        assert_eq!(caption(&f, 2), "КП от 7");
        assert_eq!(caption(&f, 3), "IMDb от 8");
    }
}
