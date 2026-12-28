use super::Entry;
use scraper::{ElementRef, Html, Selector};
use url::Url;

#[cfg(test)]
mod tests;

pub fn path(_site: usize, host: &str, query: &str, page: usize) -> String {
    let page = page.max(1);
    let suffix = if page == 1 { String::new() } else { format!("page/{page}/") };
    let query = query.trim();
    if host == "lordfilm.info" {
        if query.is_empty() { return format!("/films/{suffix}"); }
        let q = url::form_urlencoded::Serializer::new(String::new()).append_pair("q", query).finish();
        return if page == 1 { format!("/search?{q}") } else { format!("/films/{suffix}?{q}") };
    }
    if query.is_empty() {
        return if host == "zetflix.run" { format!("/{suffix}") } else { format!("/lastnews/{suffix}") };
    }
    let mut args = url::form_urlencoded::Serializer::new(String::new());
    args.append_pair("do", "search").append_pair("subaction", "search").append_pair("story", query);
    if matches!(host, "lordfilm.vc" | "www.zetflix.club") { args.append_pair("titleonly", "3"); }
    if page > 1 { args.append_pair("search_start", &page.to_string()); }
    format!("/?{}", args.finish())
}

fn first<'a>(node: ElementRef<'a>, css: &str) -> Option<ElementRef<'a>> {
    node.select(&Selector::parse(css).unwrap()).next()
}

fn text(node: ElementRef<'_>) -> String {
    node.text().flat_map(str::split_whitespace).collect::<Vec<_>>().join(" ")
}

fn value(node: ElementRef<'_>, css: &str) -> String {
    first(node, css).map(text).unwrap_or_default()
}

fn address(base: &Url, raw: &str, image: bool) -> Option<Url> {
    let raw = if image { raw.split('|').next()? } else { raw };
    if raw.is_empty() || raw.contains('\\') || raw.len() > 2048 { return None; }
    let url = base.join(raw).ok()?;
    if url.scheme() != "https" || url.port().is_some() || !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    let cache = image && base.host_str() == Some("lordfilm.info") && url.host_str() == Some("lordfilms.day")
        && url.path().trim_start_matches('/').starts_with("uploads/cache/");
    (cache || base.host_str() == url.host_str()).then_some(url)
}

fn year(s: &str) -> Option<u16> {
    s.split(|c: char| !c.is_ascii_digit()).filter(|v| v.len() == 4)
        .find_map(|s| s.parse().ok().filter(|n| (1888..=2100).contains(n)))
}

fn rating(s: &str) -> Option<f32> {
    let number = s.trim_start_matches(['⭐', ' ']).split(['(', ' ']).next()?;
    number.replace(',', ".").parse().ok().filter(|v| *v > 0. && *v <= 10.)
}

fn ratings(item: &mut Entry, node: ElementRef<'_>, detail: bool) {
    // У некоторых шаблонов блок .kp содержит год. Локальные голоса и рекомендации не учитываем.
    let (kp, imdb) = if detail {
        (".item__ext-rating-item.kp, .page__list-rates-item.kp, .card__rating-ext.kp",
         ".item__ext-rating-item.imdb, .page__list-rates-item.imdb, .card__rating-ext.imdb")
    } else {
        (".item__rates-item.kp, .card__rating-ext.kp", ".item__rates-item.imdb, .card__rating-ext.imdb")
    };
    item.kp = rating(&value(node, kp)).or(item.kp);
    item.imdb = rating(&value(node, imdb)).or(item.imdb);
}

fn genres(s: &str) -> Vec<String> {
    s.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

fn metadata(item: &mut Entry, node: ElementRef<'_>) {
    let rows = Selector::parse(".page__list li, .card__list li, .item__list li, .item__meta li, .pmovie__header-list li").unwrap();
    for row in node.select(&rows) {
        let line = text(row);
        let Some((key, raw)) = line.split_once(':') else { continue };
        let raw = raw.trim();
        if raw.is_empty() { continue; }
        match key.trim() {
            "Год" | "Год выхода" | "Год выпуска" => item.year = year(raw).unwrap_or(item.year),
            "Страна" | "Страны" => item.country = raw.replace(" ,", ","),
            "Жанр" | "Жанры" => {
                let links: Vec<_> = row.select(&Selector::parse("a").unwrap()).map(text).filter(|s| !s.is_empty()).collect();
                item.genres = if links.is_empty() { genres(raw) } else { links };
            }
            "Сезоны" | "Добавлено" if raw.contains("сезон") => item.series = Some(true),
            "Рейтинг" => {
                for tag in row.select(&Selector::parse("span").unwrap()) {
                    let label = text(tag);
                    if let Some(s) = label.strip_prefix("IMDb ") { item.imdb = rating(s).or(item.imdb); }
                    if let Some(s) = label.strip_prefix("Kinopoisk ") { item.kp = rating(s).or(item.kp); }
                }
            }
            _ => {}
        }
    }
}

fn id(s: &str) -> Option<String> {
    (!s.is_empty() && s.len() <= 10 && s.bytes().all(|b| b.is_ascii_digit()) && !s.starts_with('0')).then(|| s.to_owned())
}

fn card(site: usize, base: &Url, node: ElementRef<'_>) -> Option<Entry> {
    let link = first(node, "a.item__title, .item__title a, a.item-card__title, .card__title a")?;
    let url = address(base, link.attr("href")?, false)?;
    let kind = url.path().split('/').nth(1)?;
    if !url.path().ends_with(".html") && !matches!(kind, "series" | "multseries" | "film" | "multfilm") {
        return None;
    }
    let label = text(link);
    let mut title = label.as_str();
    let mut series = match kind {
        "series" | "multseries" => Some(true),
        "films" | "film" | "cartoons" | "multfilm" => Some(false),
        _ => None,
    };
    let date = value(node, ".item__year");
    let mut release = year(&date);
    if let Some((name, suffix)) = label.trim_end_matches(')').rsplit_once(" (") {
        match suffix {
            "Сериал" | "Мультсериал" => { title = name; series = Some(true); }
            "Фильм" | "Мультфильм" => { title = name; series = Some(false); }
            _ if suffix.len() == 4 && year(suffix).is_some() => { title = name; release = year(suffix); }
            _ => {}
        }
    }
    if title.is_empty() { return None; }
    if base.host_str() == Some("lordfilm.vc") {
        if !date.is_empty() { series = Some(date.contains("сезон")); }
        release = release.or_else(|| year(url.path().rsplit('-').next()?));
    }
    let poster = first(node, "img").and_then(|img| img.attr("data-src").or_else(|| img.attr("src")))
        .and_then(|raw| address(base, raw, true));
    let mut item = Entry {
        site, title: title.into(), url: url.into(), poster: poster.map(String::from).unwrap_or_default(),
        year: release.unwrap_or_default(), series, summary: value(node, ".card__text, .item__text"),
        ..Entry::default()
    };
    if base.host_str() == Some("lordfilm.vc") {
        item.kp_id = poster_id(&item.poster).unwrap_or_default();
    }
    if base.host_str() == Some("www.zetflix.club") {
        item.genres = genres(&value(node, ".item__tags"));
        item.country = node.select(&Selector::parse(".item__meta-item a[href*='/strana/']").unwrap())
            .map(text).collect::<Vec<_>>().join(", ");
    }
    if base.host_str() == Some("zetflix.run") { item.series = Some(false); }
    metadata(&mut item, node);
    ratings(&mut item, node, false);
    Some(item)
}

fn poster_id(poster: &str) -> Option<String> {
    id(poster.split_once("/uploads/posters/")?.1.split('.').next()?)
}

pub fn list(site: usize, base: &str, html: &str) -> Vec<Entry> {
    let Ok(base) = Url::parse(base) else { return vec![] };
    let doc = Html::parse_document(html);
    let cards = Selector::parse(".item:not(.item-poster), article.card").unwrap();
    doc.select(&cards).filter_map(|row| card(site, &base, row)).take(100).collect()
}

pub fn detail(item: &mut Entry, html: &str) {
    let Ok(base) = Url::parse(&item.url) else { return };
    let doc = Html::parse_document(html);
    let root = doc.root_element();
    let title = value(root, "title").to_lowercase();
    if title.contains("(сериал") || title.contains(" сезон") { item.series = Some(true); }
    else if title.contains("(фильм") { item.series = Some(false); }
    metadata(item, root);
    ratings(item, root, true);
    let description = first(root, ".page__text p, .item__description p")
        .or_else(|| first(root, ".page__text, .item__description")).map(text).unwrap_or_default();
    if !description.is_empty() { item.summary = description; }
    if base.host_str() == Some("lordfilm.movie") {
        item.year = year(&value(root, ".years")).unwrap_or(item.year);
        let tags: Vec<_> = root.select(&Selector::parse("span.genres").unwrap()).map(text).collect();
        if !tags.is_empty() { item.genres = tags; }
        let countries: Vec<_> = root.select(&Selector::parse("span.countries").unwrap()).map(text).collect();
        if !countries.is_empty() { item.country = countries.join(", "); }
        if let Some(url) = first(root, ".page__screen a[href^='/images/w1280/']").and_then(|e| e.attr("href"))
            .or_else(|| first(root, "meta[property='og:image']").and_then(|e| e.attr("content")))
            .and_then(|s| address(&base, s, true)).filter(|u| u.path().starts_with("/images/w1280/")) {
            item.banner = url.into();
        }
        if let Some(code) = html.split_once("www.kinopoisk.ru/film/").and_then(|(_, s)| id(s.split('/').next()?)) {
            item.kp_id = code;
        }
    }
    for frame in root.select(&Selector::parse("iframe[src]").unwrap()) {
        let Some(url) = frame.attr("src").and_then(|s| base.join(s).ok()) else { continue };
        if let Some(code) = url.query_pairs().find_map(|(k, v)| if k == "kp" { id(&v) } else { None }) {
            item.kp_id = code;
            break;
        }
    }
}
