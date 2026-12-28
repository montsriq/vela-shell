use super::*;

#[test]
fn new_service_becomes_available_without_replacing_the_open_page() {
    let mut playing=Title::new(entry(2,"Фильм",2015));
    let late=Title::new(entry(0,"Фильм",2015));
    assert!(playing.extend(&late));
    assert_eq!(playing.info.site,2);
    assert!(playing.has(&late.info.url));
    assert!(!playing.extend(&late));
    assert!(!playing.extend(&Title::new(entry(1,"Другая картина",2016))));
    assert!(playing.urls[1].is_empty());
}

#[test]
fn wide_cover_requires_matching_release_and_fails_closed_for_wrong_ids() {
    let e=entry(0,"Сериал",2015);
    let other=Entry { banner:"https://lordfilm.movie/images/w1280/a.jpg".into(),kp_id:"12".into(),..entry(2,"Сериал",2015) };
    assert_eq!(load::cover_for(&e,&other),Some(other.banner.as_str()));
    assert_eq!(load::cover_for(&Entry {kp_id:"123".into(),..e.clone()},&other),None);
    assert_eq!(load::cover_for(&Entry {series:Some(false),..e},&other),None);
}

#[test]
fn list_order_ignores_request_completion_order_and_preserves_site_rank() {
    let rows = [entry(2,"Два",2024), entry(2,"Четыре",2022), entry(0,"Один",2025), entry(0,"Три",2023)];
    let ordered = library::ordered(&rows);
    assert_eq!(ordered.iter().map(|r| r.year).collect::<Vec<_>>(), [2025,2024,2023,2022]);
}

#[test]
fn saved_title_gains_late_source_and_new_ratings_without_losing_primary_url() {
    let mut favorite = Title::new(entry(2,"Шерлок",2010));
    let other = Entry { kp: Some(8.9), ..entry(0,"Шерлок",2010) };
    assert!(favorite.refresh(&other));
    assert!(!favorite.refresh(&other));
    assert_eq!(favorite.info.kp, Some(8.9));
    assert_eq!(favorite.info.site, 2);
    assert!(favorite.has(&other.url) && favorite.valid());
    assert!(!favorite.refresh(&entry(0,"Шерлок",2014)));
}

fn entry(site: usize, title: &str, year: u16) -> Entry {
    Entry { site, url: format!("https://{}/{year}.html", SERVICES[site].hosts[0]), title: title.into(),
        year, series: Some(true), ..Entry::default() }
}

#[test]
fn match_only_the_same_release_and_kind() {
    let a = entry(0, "Шерлок", 2010);
    let mut b = entry(2, " ШЕРЛОК ", 2010);
    assert!(a.same(&b));
    b.year = 2020;
    assert!(!a.same(&b));
    b.year = 2010;
    b.series = Some(false);
    assert!(!a.same(&b));
    b.series = Some(true);
    b.kp_id = "456".into();
    assert!(!Entry { kp_id:"123".into(), ..a }.same(&b));
}

#[test]
fn enrich_ratings_without_replacing_source_or_losing_favorites() {
    let a = entry(0,"Тест",2022);
    let mut t = Title::new(Entry { kp: Some(8.1), ..a });
    let b = Entry { imdb:Some(7.9), ..entry(2,"Тест",2022) };
    t.merge(&b);
    assert_eq!(t.info.kp,Some(8.1));
    assert_eq!(t.info.imdb,Some(7.9));
    assert!(t.has(&b.url));
    assert!(t.has(&t.info.url));
    assert_eq!(t.prefer(2),2);
    assert_eq!(t.prefer(1),0);
    assert_eq!(serde_json::from_slice::<Title>(&serde_json::to_vec(&t).unwrap()).unwrap().urls, t.urls);
}

#[test]
fn filters_intersect_and_never_promote_missing_scores() {
    let mut f = Filters { tab: 2, year: 2010, genre: "Детектив".into(), country:"США".into(),
        kp:8, imdb:7, ..Filters::default() };
    let mut t = Title::new(entry(2,"Шерлок",2010));
    t.info.genres.push("детектив".into());
    t.info.country = "США, Германия".into();
    t.info.kp = Some(8.0);
    assert!(!f.accepts(&t));
    t.info.imdb = Some(7.1);
    assert!(f.accepts(&t));
    f.tab=1;
    assert!(!f.accepts(&t));
    f.tab=2;
    f.year=2011;
    assert!(!f.accepts(&t));
    f.year=0;
    f.source=Some(0);
    assert!(!f.accepts(&t));
}

#[test]
fn invalid_sites_and_injected_hosts_do_not_reach_playback() {
    let mut t = Title::new(entry(0,"Тест",2000));
    assert!(t.valid());
    t.urls[2] = "https://www.zetflix.club.other.example/film".into();
    assert!(!t.valid());
    assert!(!Entry {site:7, ..entry(0,"Тест",2000)}.valid());
}
