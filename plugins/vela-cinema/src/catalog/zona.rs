use super::Entry;
use scraper::{ElementRef, Html, Selector};
use url::Url;

pub fn paths(query: &str, page: usize) -> Vec<String> {
    // У веб-версий подтверждены эти две ленты. Поиск по ним выполняет общий каталог.
    if page != 1 || !query.trim().is_empty() { return vec![]; }
    vec!["/movies".into(), "/tvseries".into()]
}

fn text(node: ElementRef<'_>) -> String {
    node.text().flat_map(str::split_whitespace).collect::<Vec<_>>().join(" ")
}

fn year(s: &str) -> Option<u16> {
    s.parse::<u16>().ok().filter(|y| (1888..=2100).contains(y))
}

fn score(s: &str) -> Option<f32> {
    s.replace(',', ".").parse::<f32>().ok().filter(|n| *n > 0. && *n <= 10.)
}

fn classic_title(text: &str) -> Option<(&str, u16)> {
    let (rest, y) = text.rsplit_once(' ')?;
    let (name, rating) = rest.rsplit_once(' ')?;
    score(rating)?;
    Some((name, year(y)?))
}

fn https(base: &Url, value: &str) -> Option<Url> {
    let url = base.join(value).ok()?;
    (url.scheme() == "https" && url.username().is_empty() && url.password().is_none()
        && url.port().is_none()).then_some(url)
}

fn poster(item: &mut Entry, base: &Url, el: ElementRef<'_>) {
    let css = el.attr("style").and_then(|s| s.split_once("url(")?.1.split_once(')'))
        .map(|(src, _)| src.trim().trim_matches(['\'', '"']));
    let Some(url) = [el.attr("data-src"), el.attr("data-original"), css, el.attr("src"), el.attr("content")]
        .into_iter().flatten().filter(|s| !s.is_empty()).find_map(|s| https(base, s)) else { return };
    if matches!(url.host_str(), Some("img1.zonapic.com" | "img2.zonapic.com" | "img3.zonapic.com" | "img4.zonapic.com")) {
        if !url.path().starts_with("/images/film_") { return; }
        let id = url.path().rsplit('/').next().unwrap_or_default().split('.').next().unwrap_or_default();
        if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) {
            item.kp_id = id.to_owned();
        }
    } else if url.host_str() != base.host_str() { return; }
    item.poster = url.into();
}

pub fn list(base: &str, html: &str) -> Vec<Entry> {
    let Ok(base) = Url::parse(base) else { return vec![] };
    let doc = Html::parse_document(html);
    let links = Selector::parse("a[href]").unwrap();
    let imgs = Selector::parse("img, [data-src], [style*=url]").unwrap();
    let mut items: Vec<Entry> = Vec::new();
    for link in doc.select(&links) {
        let Some(mut url) = link.attr("href").and_then(|s| https(&base, s)) else { continue };
        if url.host_str() != base.host_str() { continue; }
        let Some((kind, slug)) = url.path().trim_matches('/').split_once('/') else { continue };
        let series = match kind { "movies" => false, "tvseries" => true, _ => continue };
        if slug.is_empty() || slug == "filter" || !slug.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) {
            continue;
        }
        url.set_query(None);
        url.set_fragment(None);
        let href = url.as_str().trim_end_matches('/');
        let index = items.iter().position(|e| e.url == href).unwrap_or_else(|| {
            items.push(Entry { url: href.to_owned(), site: 1, series: Some(series), ..Entry::default() });
            items.len() - 1
        });
        let item = &mut items[index];
        let title = text(link);
        // Старая версия объединяет название, собственную оценку ZONA и год в одной ссылке.
        if let Some((name, y)) = classic_title(&title) {
            item.title = name.to_owned();
            item.year = y;
        } else if !title.is_empty() && (!title.contains([',', '.']) || score(&title).is_none()) {
            item.title = title;
        }
        // Новый шаблон разносит постер и название по двум ссылкам на одну карточку.
        let mut card = link;
        for parent in link.ancestors().filter_map(ElementRef::wrap).take(4) {
            if parent.select(&links).any(|a| a.attr("href") != link.attr("href")) { break; }
            card = parent;
            if card.select(&links).nth(1).is_some() { break; }
        }
        if item.year == 0 {
            item.year = card.text().find_map(|s| year(s.trim())).unwrap_or_default();
        }
        if item.poster.is_empty() {
            for img in std::iter::once(link).chain(card.select(&imgs)) {
                poster(item, &base, img);
                if !item.poster.is_empty() { break; }
            }
        }
        if items.len() >= 240 { break; }
    }
    items.retain(|e| !e.title.is_empty());
    items
}

pub fn detail(item: &mut Entry, html: &str) {
    let Ok(base) = Url::parse(&item.url) else { return };
    let doc = Html::parse_document(html);
    for link in doc.select(&Selector::parse("a[href*='/filter/']").unwrap()) {
        let Some(url) = link.attr("href").and_then(|s| https(&base, s)) else { continue };
        if url.host_str() != base.host_str() { continue; }
        let name = text(link).trim_end_matches(',').trim().to_owned();
        if name.is_empty() { continue; }
        if url.path().contains("/filter/genre-") && !item.genres.contains(&name) {
            item.genres.push(name);
        } else if url.path().contains("/filter/country-") && item.country.is_empty() {
            item.country = name;
        }
    }
    if item.year == 0 {
        if let Some(t) = doc.select(&Selector::parse("title").unwrap()).next() {
            item.year = text(t).split(['(', ')']).find_map(year).unwrap_or_default();
        }
    }
    if item.poster.is_empty() {
        for img in doc.select(&Selector::parse("meta[property='og:image'], img[src*='/images/film_']").unwrap()) {
            poster(item, &base, img);
            if !item.poster.is_empty() { break; }
        }
    }
    if let Some(summary) = doc.select(&Selector::parse("[itemprop=description], h2 + p").unwrap()).next() {
        item.summary = summary.attr("content").map(str::to_owned).unwrap_or_else(|| text(summary));
    }
    // Смешанную оценку ZONA нельзя принимать за оценку Кинопоиска или IMDb.
    for (selector, value) in [
        ("[class*=kinopoisk], [title*='Кинопоиск' i], [title*='КиноПоиск'], [title*='kinopoisk' i]", &mut item.kp),
        ("[class*=imdb], [title*='imdb' i]", &mut item.imdb),
    ] {
        if value.is_none() {
            *value = doc.select(&Selector::parse(selector).unwrap()).find_map(|el| score(&text(el)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_catalog_joins_the_two_links_and_ignores_zona_score() {
        let items = list("https://w1.zona.im/tvseries", r#"
            <section>
             <div><a href="/tvseries/sherlok"><img data-src="//img3.zonapic.com/images/film_240/502/502838.jpg">8,9</a>
                  <span>2010</span><a href="/tvseries/sherlok">Шерлок</a></div>
             <div><a href="/tvseries/prazdniki-2023">8,2</a><span>2023</span>
                  <a href="/tvseries/prazdniki-2023">Праздники</a></div>
            </section>"#);
        assert_eq!(items.len(), 2);
        let item = &items[0];
        assert_eq!(item.title, "Шерлок");
        assert_eq!(item.series, Some(true));
        assert_eq!(item.url, "https://w1.zona.im/tvseries/sherlok");
        assert_eq!(item.poster, "https://img3.zonapic.com/images/film_240/502/502838.jpg");
        assert_eq!(item.kp_id, "502838");
        assert_eq!((item.year, item.kp, item.imdb), (2010, None, None));
        assert_eq!(items[1].year, 2023);
        assert_eq!(items[1].poster, "");
    }

    #[test]
    fn classic_cards_keep_numerals_and_exclude_external_targets() {
        let items = list("https://w140.zona.plus/", r#"
            <li><a href="/movies/odin-doma">Один дома 8.2 1990</a></li>
            <li><a href="/movies/odin-doma-2"><span>Один дома 2</span><span>7.8</span><span>1992</span></a></li>
            <a href="/tvseries/sherlok/season-1/episode-3">3 серия</a>
            <a href="/movies/filter/year-2026">Новинки</a>
            <a href="//w140.zona.plus.evil.test/movies/film">Подмена</a>
            <a href="https://john@w140.zona.plus/movies/film">Подмена</a>"#);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Один дома");
        assert_eq!(items[0].series, Some(false));
        assert_eq!(items[1].title, "Один дома 2");
        assert_eq!(items[1].year, 1992);
    }

    #[test]
    fn details_use_only_attributed_ratings_and_film_posters() {
        let mut item = Entry { url: "https://w1.zona.im/movies/odin-doma".into(), ..Entry::default() };
        detail(&mut item, r#"
            <meta property="og:image" content="https://img1.zonapic.com/images/film_240/8/8124.jpg">
            <h1>Один дома</h1><span>8,2</span><span title="Кинопоиск">8,3</span><span class="rating-imdb">7.8</span>
            <h2>Описание</h2><p>Описание фильма.</p>
            <a href="/movies/filter/genre-semeinyi">семейный,</a>
            <a href="/movies/filter/country-ssha">США</a>"#);
        assert_eq!((item.kp, item.imdb), (Some(8.3), Some(7.8)));
        assert_eq!(item.genres, ["семейный"]);
        assert_eq!(item.country, "США");
        assert_eq!(item.summary, "Описание фильма.");
        assert_eq!(item.kp_id, "8124");
    }
}
