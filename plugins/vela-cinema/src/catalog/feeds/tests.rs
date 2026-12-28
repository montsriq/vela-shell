use super::*;

#[test]
fn prefer_a_wide_still_to_the_promo_with_text() {
    let mut e=Entry { url:"https://lordfilm.movie/film/name/".into(),..Default::default() };
    detail(&mut e,r#"<meta property="og:image" content="/images/w1280/promo.jpg">
        <div class="page__screen"><a href="/images/w1280/still.jpg"></a></div>"#);
    assert_eq!(e.banner,"https://lordfilm.movie/images/w1280/still.jpg");
}

#[test]
fn poster_metadata_is_not_part_of_the_image_filename() {
    let root = Url::parse("https://www.zetflix.club/").unwrap();
    let img = address(&root, "/uploads/610x900_251.jpg|1|0|", true).unwrap();
    assert_eq!(img.path(), "/uploads/610x900_251.jpg");
}

#[test]
fn lordfilm_keeps_seasons_distinct_from_years_and_validates_links() {
    let rows = list(0, "https://lordfilm.vc/", r#"
        <div class="item"><img src="/uploads/posters/502838.webp">
         <a class="item__title" href="/1867-sherlok-2010.html">Шерлок</a>
         <div class="item__year">(4 сезон)</div>
         <div class="item__rates-item kp">8.9</div><div class="item__rates-item imdb">9</div>
        </div>
        <div class="item"><a class="item__title" href="//lordfilm.vc.example/evil.html">Реклама</a></div>
        <div class="item"><a class="item__title" href="javascript:void(0)">Реклама</a></div>"#);
    assert_eq!(rows.len(), 1);
    let e = &rows[0];
    assert_eq!(e.poster, "https://lordfilm.vc/uploads/posters/502838.webp");
    assert_eq!((e.year, e.series, e.kp, e.imdb), (2010, Some(true), Some(8.9), Some(9.0)));
}

#[test]
fn zetflix_separates_external_ratings_from_local_votes_and_suggestions() {
    let mut rows = list(2, "https://www.zetflix.club/", r#"
        <div class="item item-card"><a class="item-card__title" href="/1052-sherlok.html">Шерлок <span>(Сериал)</span></a>
          <div class="item__tags">Криминал, Драма</div>
          <div class="item__ratingscore-ring">3.8</div>
        </div>
        <div class="item item-poster"><a class="item-poster__title" href="/other.html">Другое</a></div>"#);
    assert_eq!(rows.len(), 1);
    let e = &mut rows[0];
    assert_eq!(e.title, "Шерлок");
    assert_eq!(e.genres, ["Криминал", "Драма"]);
    assert_eq!((e.series, e.kp, e.imdb), (Some(true), None, None));
    detail(e, r#"
        <div class="item__ext-rating-item kp">8.9</div>
        <div class="item__ext-rating-item imdb">9.0</div>
        <ul class="item__list"><li><span>Год:</span><a>2010</a></li></ul>
        <div class="page__text"><h3>Сюжет:</h3><div><p>Описание.</p><p>Смотрите онлайн</p></div></div>
        <iframe src="https://player.test/?kp=502838&amp;extra=1"></iframe>"#);
    assert_eq!(e.kp_id, "502838");
    assert_eq!(e.summary, "Описание.");
    assert_eq!((e.year, e.kp, e.imdb), (2010, Some(8.9), Some(9.0)));
}

#[test]
fn card_metadata_and_unrated_items() {
    let mut rows = list(2, "https://zetflix.run/", r#"
        <article class="card"><h2 class="card__title"><a href="/abc.html">Север</a></h2>
        <ul class="card__list"><li><span>Год выпуска:</span> 2004</li>
        <li><span>Жанр:</span> <a>Драма</a>, <a>Триллер</a></li>
        <li><span>Страна:</span> Испания</li></ul>
        <div class="card__rating-ext kp">7,7 <span></span></div>
        <div class="card__rating-ext imdb">0</div></article>"#);
    let e = &mut rows[0];
    detail(e, r#"<div class="item__rates-item imdb">8.1</div>"#);
    assert_eq!((e.year, e.series, e.kp, e.imdb), (2004, Some(false), Some(7.7), None));
    assert_eq!(e.genres, ["Драма", "Триллер"]);
    assert_eq!(e.country, "Испания");
}

#[test]
fn poster_year_and_vote_count_are_not_scores() {
    let rows = list(0, "https://lordfilm.movie/", r#"
        <div class="item"><a class="item__title" href="/film/the-odyssey-57053/">Одиссея</a>
        <div class="item__rates-item kp">2026</div>
        <div class="item__rates-item imdb">⭐ 8.3</div></div>"#);
    let mut e = rows.into_iter().next().unwrap();
    assert_eq!((e.kp, e.imdb), (None, Some(8.3)));
    detail(&mut e, r#"
        <meta property="og:image" content="/images/w1280/cover.jpg">
        <span class="years">2026</span>
        <div class="page__list-rates-item kp"><span>8.0</span><small>(513621)</small></div>"#);
    assert_eq!((e.year, e.kp, e.imdb), (2026, Some(8.0), Some(8.3)));
    assert_eq!(e.banner, "https://lordfilm.movie/images/w1280/cover.jpg");
}

#[test]
fn queries_use_real_paging_and_preserve_user_input() {
    assert_eq!(path(2, "zetflix.run", "", 2), "/page/2/");
    assert_eq!(path(0, "lordfilm.vc", "", 2), "/lastnews/page/2/");
    let route = path(2, "www.zetflix.club", "Шерлок & Я", 2);
    assert!(route.contains("story=%D0%A8%D0%B5%D1%80%D0%BB%D0%BE%D0%BA+%26+%D0%AF"));
    assert!(route.contains("search_start=2"));
}
