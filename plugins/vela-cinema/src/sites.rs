#[derive(Clone, Copy)]
pub struct Service {
    pub name: &'static str,
    pub hosts: &'static [&'static str],
}

pub const SERVICES: [Service; 3] = [
    Service { name: "LordFilm", hosts: &["lordfilm.vc", "lordfilm.info", "lordfilm.movie"] },
    Service { name: "ZONA", hosts: &["w1.zona.im", "w140.zona.plus", "w1.zona.plus"] },
    Service { name: "Zetflix", hosts: &["www.zetflix.club", "zetflix.bet", "zetflix.run"] },
];

pub fn remember(before: Option<usize>, current: usize, selected: usize) -> bool {
    before == Some(current) && current != selected
}

impl Service {
    pub fn address(self, index: usize) -> Option<String> {
        self.hosts.get(index).map(|host| format!("https://{host}/"))
    }

    // WebView2 передаёт нормализованный URI. Сравниваем всю часть до первого /.
    fn split(self, uri: &str) -> Option<(&'static str, &str)> {
        let (host, path) = uri.strip_prefix("https://")?.split_once('/')?;
        let known = self.hosts.iter().copied().find(|&allowed| allowed == host)?;
        Some((known, path))
    }

    pub fn host(self, uri: &str) -> Option<&'static str> {
        self.split(uri).map(|(host, _)| host)
    }

    pub fn allows(self, uri: &str) -> bool {
        self.host(uri).is_some()
    }

    pub fn inside(self, uri: &str) -> bool {
        self.split(uri).is_some_and(|(_, path)| !matches!(path, "" | "#"))
    }
}

const ADS: &[&str] = &[
    "adnitro.pro", "videoroll.net", "doubleclick.net", "googlesyndication.com", "adservice.google.com",
    "googletagservices.com", "imasdk.googleapis.com", "adfox.ru", "an.yandex.ru", "ads.adfox.ru",
    "adriver.ru", "ad.mail.ru", "ads.betweendigital.com", "adlook.me", "adwile.com", "advmaker.ru",
    "exchange.buzzoola.com", "ads.vk.com", "adtech.mail.ru", "videonow.ru",
    "alloviewroll.com", "prestreamnos.to",
    "propellerads.com", "popads.net", "popcash.net", "onclickads.net", "clickadu.com", "trafficstars.com",
    "mc.yandex.ru", "counter.yadro.ru", "liveinternet.ru", "top-fwz1.mail.ru",
];

pub fn blocked(uri: &str) -> bool {
    let Some((mut host, path)) = uri.strip_prefix("https://").or_else(|| uri.strip_prefix("http://"))
        .and_then(|s| s.split_once('/')) else { return false };
    host = host.rsplit('@').next().unwrap_or_default().split(':').next().unwrap_or_default().trim_end_matches('.');
    let path = path.split(['?', '#']).next().unwrap_or_default();
    if path == "vasts" && host.ends_with(".cdnvideohub.com") { return true; }
    loop {
        if ADS.contains(&host) { return true; }
        let Some((_, rest)) = host.split_once('.') else { break };
        host = rest;
    }
    matches!(path.rsplit('/').next(), Some("vast.xml" | "vmap.xml" | "vast.php" | "popunder.js" | "clickunder.js"))
        || ["pagead/", "ads/vast/", "ads/adfox/", "adfox/"].iter().any(|prefix| path.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_stops_at_catalog_and_never_opens_previous_service() {
        let site = SERVICES[0];
        assert!(!site.inside("https://lordfilm.vc/"));
        assert!(!site.inside("https://lordfilm.vc/#"));
        assert!(!site.inside("https://www.zetflix.club/film"));
        assert!(site.inside("https://lordfilm.vc/123.html"));
        assert!(site.inside("https://lordfilm.vc/?do=search"));
        assert!(site.inside("https://lordfilm.vc/#film"));
        assert_eq!(site.host("https://lordfilm.info/123"), Some("lordfilm.info"));
        assert_eq!(site.host("https://lordfilm.info.untrusted/"), None);
    }

    #[test]
    fn startup_and_late_replies_do_not_override_synced_preferences() {
        assert!(!remember(None, 1, 0));
        assert!(!remember(Some(0), 2, 1));
        assert!(remember(Some(0), 0, 1));
        assert!(!remember(Some(1), 1, 1));
    }

    #[test]
    fn probes_only_known_catalogs_and_stops_after_the_last_one() {
        for service in SERVICES {
            assert!(!service.name.is_empty());
            assert!(service.hosts.len() >= 2);
            for (i, host) in service.hosts.iter().enumerate() {
                assert!(service.allows(&format!("https://{host}/films/?q=тест")));
                assert_eq!(service.address(i), Some(format!("https://{host}/")));
                assert!(!service.allows(&format!("https://{host}.other.net/")));
                assert!(!service.allows(&format!("https://{host}@other.net/")));
            }
            assert_eq!(service.address(service.hosts.len()), None);
        }
    }

    #[test]
    fn cannot_leave_the_active_service() {
        for url in ["file:///a", "javascript:void(0)", "http://lordfilm.movie",
                    "https://lordfilm.movie:8000/", "https://www.zetflix.club/",
                    "https://name@lordfilm.movie", "https://lordfilm.movie.evil.com/"] {
            assert!(!SERVICES[0].allows(url), "{url}");
        }
    }

    #[test]
    fn allplay_blocks_preroll_but_keeps_the_episode_and_controls() {
        for url in ["https://pc.alloviewroll.com/lists.php?type=pre",
                    "https://pc.alloviewroll.com/info.php",
                    "https://prestreamnos.to/v/example",
                    "https://cdn.prestreamnos.to/video/17/104/144_360p.mp4"] {
            assert!(blocked(url), "{url}");
        }
        for url in ["https://tories-as.stravers.live/bnsi/movies/8929",
                    "https://15-10-a2-r401.userplay.live/1/example/master.m3u8",
                    "https://15-10-a2-r401.userplay.live/1/example/seg-1-f1-v1-a1.m4s",
                    "https://player.test/lists.php?from=pc.alloviewroll.com",
                    "https://notprestreamnos.to/video/film.mp4"] {
            assert!(!blocked(url), "{url}");
        }
    }

    #[test]
    fn ad_filter_respects_domain_and_path_boundaries() {
        for url in ["https://adnitro.pro/tag", "https://r.videoroll.net/p.js",
                    "https://a.b.doubleclick.net/ad", "https://player.test/vast.xml?x=3",
                    "https://plapi.cdnvideohub.com/vasts?pub=1", "https://ya.ru/adfox/123/getCode",
                    "https://yandex.ru/ads/adfox/123/getCode/", "https://exchange.buzzoola.com/ad/42"] {
            assert!(blocked(url), "{url}");
        }
        for url in ["https://notadnitro.pro/", "https://cdnvideohub.com/streams/episode.m3u8",
                    "https://plapi.cdnvideohub.com/videos", "https://player.cdnvideohub.com/s2/stable/video-player.umd.js",
                    "https://a.tv/watch?q=doubleclick.net", "https://player.test/advertising-movie/"] {
            assert!(!blocked(url), "{url}");
        }
    }
}
