use super::*;

pub fn normalized(s: &str) -> String {
    s.to_lowercase().replace('ё', "е").split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Entry {
    pub fn valid(&self) -> bool {
        !self.title.trim().is_empty() && self.title.len() <= 800 && self.url.len() <= 2048 &&
            SERVICES.get(self.site).is_some_and(|s| s.inside(&self.url)) &&
            !self.url.contains('\\') && !self.url.chars().any(char::is_control)
    }

    pub fn same(&self, b: &Self) -> bool {
        if self.url == b.url { return true; }
        if !self.kp_id.is_empty() && !b.kp_id.is_empty() { return self.kp_id == b.kp_id; }
        self.year > 0 && self.year == b.year && self.series.is_some() && self.series == b.series
            && normalized(&self.title) == normalized(&b.title)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Title {
    pub info: Entry,
    pub urls: [String; 3],
}

impl Title {
    pub fn new(info: Entry) -> Self {
        let mut urls = [const { String::new() }; 3];
        urls[info.site] = info.url.clone();
        Self { info, urls }
    }

    pub fn valid(&self) -> bool {
        self.info.valid() && self.urls[self.info.site] == self.info.url &&
            self.urls.iter().enumerate().all(|(i,u)| u.is_empty() || (SERVICES[i].inside(u)
                && u.len() <= 2048 && !u.contains('\\') && !u.chars().any(char::is_control)))
    }

    pub fn has(&self, uri: &str) -> bool {
        !uri.is_empty() && self.urls.iter().any(|u| u == uri)
    }

    pub fn matches(&self, other: &Title) -> bool {
        self.info.same(&other.info) || other.urls.iter().any(|u| self.has(u))
    }

    pub fn prefer(&self, site: usize) -> usize {
        if self.urls.get(site).is_some_and(|u| !u.is_empty()) { site } else { self.info.site }
    }

    pub fn extend(&mut self, other:&Title)->bool {
        if !self.matches(other) { return false; }
        let count=self.urls.iter().filter(|u|u.is_empty()).count();
        self.merge(&other.info);
        for (u,s) in self.urls.iter_mut().zip(&other.urls) {
            if u.is_empty() { u.clone_from(s); }
        }
        count!=self.urls.iter().filter(|u|u.is_empty()).count()
    }

    pub fn merge(&mut self, b: &Entry) {
        if self.urls[b.site].is_empty() { self.urls[b.site].clone_from(&b.url); }
        let a = &mut self.info;
        if a.kp_id.is_empty() { a.kp_id.clone_from(&b.kp_id); }
        if a.summary.is_empty() { a.summary.clone_from(&b.summary); }
        if a.poster.is_empty() { a.poster.clone_from(&b.poster); }
        if a.banner.is_empty() { a.banner.clone_from(&b.banner); }
        if a.country.is_empty() { a.country.clone_from(&b.country); }
        if a.genres.is_empty() { a.genres.clone_from(&b.genres); }
        if a.year == 0 { a.year = b.year; }
        a.kp = a.kp.or(b.kp);
        a.imdb = a.imdb.or(b.imdb);
        a.series = a.series.or(b.series);
    }

    pub fn refresh(&mut self, e:&Entry) -> bool {
        if !self.has(&e.url) && !self.info.same(e) { return false; }
        let before=self.info.clone();
        let added=self.urls[e.site].is_empty();
        self.merge(e);
        if self.info.site==e.site {
            self.info.kp=e.kp.or(self.info.kp);
            self.info.imdb=e.imdb.or(self.info.imdb);
        }
        added || before!=self.info
    }
}

#[derive(Default, Clone, PartialEq)]
pub struct Filters {
    pub tab: usize,
    pub year: u16,
    pub genre: String,
    pub country: String,
    pub kp: u8,
    pub imdb: u8,
    pub source: Option<usize>,
    pub sort: usize,
}

impl Filters {
    pub fn accepts(&self, t: &Title) -> bool {
        let e = &t.info;
        let rating = |value:Option<f32>, min:u8| min == 0 || value.is_some_and(|r| r >= min as f32);
        (match self.tab { 1 => e.series == Some(false), 2 => e.series == Some(true), _ => true })
            && (self.year == 0 || e.year == self.year)
            && (self.genre.is_empty() || e.genres.iter().any(|g| normalized(g) == normalized(&self.genre)))
            && (self.country.is_empty() || countries(&e.country).any(|s| normalized(s) == normalized(&self.country)))
            && rating(e.kp,self.kp) && rating(e.imdb,self.imdb)
            && self.source.is_none_or(|i| !t.urls[i].is_empty())
    }
    pub fn active(&self) -> bool {
        self.year != 0 || !self.genre.is_empty() || !self.country.is_empty() || self.kp != 0 || self.imdb != 0 || self.source.is_some()
    }
}

pub fn countries(s:&str) -> impl Iterator<Item=&str> {
    s.split([',','/',';']).map(str::trim).filter(|s| !s.is_empty())
}

#[derive(Default, Serialize, Deserialize, Clone, Copy)]
pub struct Progress {
    pub pos: u32,
    pub duration: u32,
    pub season: u32,
    pub episode: u32,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Saved {
    #[serde(default)]
    pub source: usize,
    #[serde(skip)]
    pub protected:bool,
    pub favorites: Vec<Title>,
    pub last: Option<Title>,
    pub progress: Progress,
}

impl Saved {
    pub fn read() -> Self {
        let mut saved: Self = read("saved.json").unwrap_or_else(||Self{
            protected:dir().join("saved.json").try_exists().unwrap_or(true),..Self::default()
        });
        saved.favorites.retain(Title::valid);
        saved.last = saved.last.filter(Title::valid);
        saved
    }

    pub fn favorite(&self, t:&Title) -> bool { self.favorites.iter().any(|f| f.matches(t)) }

    pub fn toggle(&mut self, t: &Title) {
        if self.favorite(t) {
            self.favorites.retain(|f| !f.matches(t));
        } else {
            self.favorites.insert(0,t.clone());
        }
    }

    pub fn save(&self) -> bool { !self.protected && write("saved.json",self) }
}

pub(super) fn read<T:serde::de::DeserializeOwned>(file:&str) -> Option<T> {
    let path=dir().join(file);
    if path.metadata().ok()?.len() > 8<<20 { return None; }
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

pub(super) fn write<T:Serialize>(file:&str, data:&T) -> bool {
    serde_json::to_vec(data).is_ok_and(|bytes| bytes.len() <= 8<<20 &&
        winrust_common::style::write_atomic_bytes(&dir().join(file),&bytes).is_ok())
}
