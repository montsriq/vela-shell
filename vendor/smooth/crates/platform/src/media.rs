//! What is playing, from whichever app plays it.
use crate::image::{self, Pixels};
use crate::Post;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::Instant;
use windows::core::*;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Storage::Streams::*;

mod video;
pub use video::windows as video_windows;

type Session = GlobalSystemMediaTransportControlsSession;
type Manager = GlobalSystemMediaTransportControlsSessionManager;

#[derive(Clone, Debug)]
pub struct Track {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<Arc<Pixels>>,
    pub playing: bool,
    /// Seconds at the moment `at`.
    pub position: f64,
    pub duration: f64,
    pub at: Instant,
    pub can_next: bool,
    pub can_prev: bool,
    pub can_seek: bool,
    /// How many apps offer something to play.
    pub sources: usize,
}
impl Track {
    pub fn now(&self) -> f64 {
        let p = self.position + if self.playing { self.at.elapsed().as_secs_f64() } else { 0.0 };
        if self.duration > 0.0 {
            p.min(self.duration)
        } else {
            p
        }
    }
}
impl PartialEq for Track {
    fn eq(&self, o: &Self) -> bool {
        let same_cover = match (&self.cover, &o.cover) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        same_cover
            && (&self.app, &self.title, &self.artist, self.playing, self.duration, self.can_next, self.can_prev, self.can_seek, self.sources)
                == (&o.app, &o.title, &o.artist, o.playing, o.duration, o.can_next, o.can_prev, o.can_seek, o.sources)
            && (self.now() - o.now()).abs() < 1.5
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// Sessions came or went; look again.
    Sessions,
    /// Something about the current one changed.
    Changed,
    /// Title or cover changed.
    Song,
    Toggle,
    Next,
    Prev,
    Seek(f64),
    /// Follow the next app that has something to play.
    Other,
    Players,
    Sources((String, String)),
    Videos(Option<Vec<String>>),
    Metadata(u64),
    Preview(u64, Button),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Previous,
    Play,
    Pause,
    Next,
}

/// Window previews need only the transport state, even for players that are not current.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub key: u64,
    pub app: String,
    pub playing: bool,
    pub can_play_pause: bool,
    pub can_prev: bool,
    pub can_next: bool,
}

struct Transport {
    key: u64,
    app: String,
    session: Session,
    token: i64,
    meta_token: Option<i64>,
    kind: video::Classification,
}
impl Transport {
    fn new(key: u64, session: Session, tx: &Sender<Cmd>) -> Result<Self> {
        let app = session.SourceAppUserModelId()?.to_string();
        let changed = tx.clone();
        let token = session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
            let _ = changed.send(Cmd::Players);
            Ok(())
        }))?;
        let tx = tx.clone();
        let meta_token = session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
            let _ = tx.send(Cmd::Metadata(key));
            Ok(())
        })).ok();
        Ok(Self { key, app, session, token, meta_token, kind: Default::default() })
    }

    fn state(&mut self, windows: Option<&[String]>) -> Result<Option<Player>> {
        let info = self.session.GetPlaybackInfo()?;
        if let Some(titles) = windows {
            if self.kind.hidden(info.PlaybackType().and_then(|t| t.Value()).ok(), titles) {
                return Ok(None);
            }
        }
        let c = info.Controls()?;
        let playing = info.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        Ok(Some(Player {
            key: self.key,
            app: self.app.clone(),
            playing,
            can_play_pause: c.IsPlayPauseToggleEnabled()? || if playing { c.IsPauseEnabled()? } else { c.IsPlayEnabled()? },
            can_prev: c.IsPreviousEnabled()?,
            can_next: c.IsNextEnabled()?,
        }))
    }

    fn press(&self, button: Button) -> Result<()> {
        let s = &self.session;
        let info = s.GetPlaybackInfo()?;
        let c = info.Controls()?;
        let playing = info.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        match button {
            Button::Previous if c.IsPreviousEnabled()? => {
                s.TrySkipPreviousAsync()?;
            }
            Button::Next if c.IsNextEnabled()? => {
                s.TrySkipNextAsync()?;
            }
            Button::Pause if playing && c.IsPauseEnabled()? => {
                s.TryPauseAsync()?;
            }
            Button::Play if !playing && c.IsPlayEnabled()? => {
                s.TryPlayAsync()?;
            }
            Button::Play | Button::Pause if playing == (button == Button::Pause) && c.IsPlayPauseToggleEnabled()? => {
                s.TryTogglePlayPauseAsync()?;
            }
            _ => {}
        }
        Ok(())
    }
}
impl Drop for Transport {
    fn drop(&mut self) {
        let _ = self.session.RemovePlaybackInfoChanged(self.token);
        if let Some(token) = self.meta_token { let _ = self.session.RemoveMediaPropertiesChanged(token); }
    }
}

const TICKS: f64 = 1e7;

fn cover(r: &IRandomAccessStreamReference) -> Option<Pixels> {
    let s = r.OpenReadAsync().ok()?.join().ok()?;
    let n = s.Size().ok()?;
    if n == 0 || n > 20_000_000 {
        return None;
    }
    let rd = DataReader::CreateDataReader(&s.GetInputStreamAt(0).ok()?).ok()?;
    rd.LoadAsync(n as u32).ok()?.join().ok()?;
    let mut b = vec![0u8; n as usize];
    rd.ReadBytes(&mut b).ok()?;
    image::decode(&b, 400).ok()
}

struct Watch {
    session: Session,
    tokens: [i64; 3],
}
impl Watch {
    fn new(session: Session, tx: &Sender<Cmd>) -> Result<Watch> {
        let send = |c: Cmd| {
            let tx = tx.clone();
            move || {
                let _ = tx.send(c.clone());
                Ok(())
            }
        };
        let (a, b, c) = (send(Cmd::Song), send(Cmd::Changed), send(Cmd::Changed));
        let tokens = [
            session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| a()))?,
            session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| b()))?,
            session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| c()))?,
        ];
        Ok(Watch { session, tokens })
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.tokens[0]);
        let _ = self.session.RemovePlaybackInfoChanged(self.tokens[1]);
        let _ = self.session.RemoveTimelinePropertiesChanged(self.tokens[2]);
    }
}

fn read(s: &Session, song: &(String, String, Option<Arc<Pixels>>), sources: usize) -> Result<Track> {
    let i = s.GetPlaybackInfo()?;
    let c = i.Controls()?;
    let t = s.GetTimelineProperties()?;
    let playing = i.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let end = t.EndTime()?.Duration as f64 / TICKS - t.StartTime()?.Duration as f64 / TICKS;
    // The position is as old as its timestamp says.
    let stamp = t.LastUpdatedTime()?.UniversalTime as f64 / TICKS - 11_644_473_600.0;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    let age = if playing && stamp > 1e9 { (now - stamp).clamp(0.0, 6.0 * 3600.0) } else { 0.0 };
    Ok(Track {
        app: s.SourceAppUserModelId()?.to_string(),
        title: song.0.clone(),
        artist: song.1.clone(),
        cover: song.2.clone(),
        playing,
        position: (t.Position()?.Duration as f64 / TICKS + age).max(0.0),
        duration: end.max(0.0),
        at: Instant::now(),
        can_next: c.IsNextEnabled()?,
        can_prev: c.IsPreviousEnabled()?,
        can_seek: c.IsPlaybackPositionEnabled()? && end > 0.0,
        sources,
    })
}

pub fn start(post: Post<Option<Track>>, post_players: Post<Vec<Player>>, ignore_videos: bool, mut sources: (String, String)) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("media", move || {
        let Ok(m) = Manager::RequestAsync().and_then(|a| a.join()) else { return };
        let send = own.clone();
        let _ = m.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Sessions);
            Ok(())
        }));
        let send = own.clone();
        let _ = m.SessionsChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Sessions);
            Ok(())
        }));
        let mut watch: Option<Watch> = None;
        let mut picked: Option<String> = None;
        let mut song = (String::new(), String::new(), None);
        let mut last: Option<Track> = None;
        let mut cmd = Cmd::Sessions;
        let mut transports = Vec::new();
        let mut players = Vec::new();
        let mut sequence = 0;
        let mut videos = ignore_videos.then(Vec::new);
        let mut all: Vec<Session> = vec![];
        loop {
            if let Cmd::Sources(lists) = cmd {
                sources = lists;
                cmd = Cmd::Sessions;
            }
            let mut refresh = cmd == Cmd::Sessions;
            if let Cmd::Videos(titles) = &mut cmd {
                refresh = videos.is_none() && titles.is_some();
                videos = titles.take();
                cmd = Cmd::Players;
            }
            if cmd == Cmd::Sessions {
                all = m.GetSessions().map(|v| v.into_iter().filter(|s| {
                    s.SourceAppUserModelId().is_ok_and(|id| allowed(&id.to_string(), &sources.0, &sources.1))
                }).collect()).unwrap_or_default();
                // A stale preview click must never control a replacement session.
                transports = all
                    .iter()
                    .filter_map(|s| {
                        sequence += 1;
                        Transport::new(sequence, s.clone(), &own).ok()
                    })
                    .collect();
            }
            if let Cmd::Preview(key, button) = cmd {
                if let Some(p) = transports.iter().find(|p| p.key == key && players.iter().any(|a: &Player| a.key == key)) {
                    let _ = p.press(button);
                }
            }
            if let Cmd::Metadata(key) = cmd {
                if videos.is_some() {
                    if let Some(t) = transports.iter_mut().find(|t| t.key == key) {
                        t.kind.refresh(&t.session, &t.app);
                        cmd = Cmd::Players;
                    }
                }
            }
            if cmd == Cmd::Changed && videos.is_some() && transports.iter().any(|p| p.kind.pending_duration) {
                for t in &mut transports { t.kind.check_duration(&t.session); }
                cmd = Cmd::Players;
            }
            if matches!(cmd, Cmd::Sessions | Cmd::Players) {
                if refresh && videos.is_some() {
                    for t in &mut transports { t.kind.refresh(&t.session, &t.app); }
                }
                all.clear();
                let next: Vec<_> = transports.iter_mut().filter_map(|p| {
                    let state = p.state(videos.as_deref()).ok()??;
                    all.push(p.session.clone());
                    Some(state)
                }).collect();
                if players != next {
                    players = next;
                    post_players(players.clone());
                }
            }
            let name = |s: &Session| s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
            if cmd == Cmd::Other && all.len() > 1 {
                let at = watch.as_ref().and_then(|w| all.iter().position(|s| name(s) == name(&w.session))).unwrap_or(0);
                picked = Some(name(&all[(at + 1) % all.len()]));
            }
            if matches!(cmd, Cmd::Sessions | Cmd::Other | Cmd::Players) || watch.is_none() {
                let manual = picked.as_ref().and_then(|p| all.iter().find(|s| name(s) == *p).cloned());
                if manual.is_none() { picked = None; }
                let chosen = manual.or_else(|| {
                    let current = m.GetCurrentSession().ok().filter(|s| all.contains(s));
                    let key = transports.iter().find(|t| Some(&t.session) == current.as_ref()).map(|t| t.key);
                    playing_key(&players, key)
                        .and_then(|k| transports.iter().find(|t| t.key == k))
                        .map(|t| t.session.clone())
                        .or(current)
                        .or_else(|| all.first().cloned())
                });
                let same = matches!((&watch, &chosen), (Some(w), Some(c)) if w.session == *c);
                if !same {
                    song = Default::default();
                    watch = chosen.and_then(|c| Watch::new(c, &own).ok());
                    cmd = Cmd::Song;
                }
            }
            if let Some(w) = &watch {
                let s = &w.session;
                let _ = match cmd {
                    Cmd::Toggle => s.TryTogglePlayPauseAsync().map(|_| ()),
                    Cmd::Next => s.TrySkipNextAsync().map(|_| ()),
                    Cmd::Prev => s.TrySkipPreviousAsync().map(|_| ()),
                    Cmd::Seek(t) => s.TryChangePlaybackPositionAsync((t * TICKS) as i64).map(|_| ()),
                    _ => Ok(()),
                };
                if cmd == Cmd::Song {
                    if let Ok(p) = s.TryGetMediaPropertiesAsync().and_then(|a| a.join()) {
                        let title = p.Title().map(|t| t.to_string()).unwrap_or_default();
                        let artist = p.Artist().map(|t| t.to_string()).unwrap_or_default();
                        let new = p.Thumbnail().ok().and_then(|t| cover(&t));
                        // Keep the same picture object when nothing changed, so nothing is redrawn.
                        let keep = song.0 == title && song.1 == artist && song.2.as_deref() == new.as_ref();
                        if !keep {
                            song = (title, artist, new.map(Arc::new));
                        }
                    }
                }
            } else {
                song = Default::default();
            }
            let now = watch.as_ref().and_then(|w| read(&w.session, &song, all.len()).ok()).filter(|t| !t.title.is_empty());
            if now != last {
                last = now.clone();
                post(now);
            }
            cmd = match rx.recv() {
                Ok(c) => c,
                Err(_) => break,
            };
            // Players announce every change several times over.
            while cmd == Cmd::Changed {
                match rx.try_recv() {
                    Ok(c) => cmd = c,
                    Err(_) => break,
                }
            }
        }
    });
    tx
}

fn allowed(app: &str, allow: &str, block: &str) -> bool {
    let norm = |s: &str| s.trim().rsplit(['\\','/']).next().unwrap_or("").to_lowercase();
    let id = norm(app);
    let matches = |s: &str| norm(s).trim_end_matches(".exe") == id.trim_end_matches(".exe");
    let list = |s: &str| s.split([',',';']).filter(|v| !v.trim().is_empty()).map(str::to_owned).collect::<Vec<_>>();
    let permits = list(allow);
    !codex_source(app) && !list(block).iter().any(|s| matches(s)) && (permits.is_empty() || permits.iter().any(|s| matches(s)))
}

fn codex_source(app: &str) -> bool {
    let id = app.rsplit(['\\', '/']).next().unwrap_or(app);
    id.eq_ignore_ascii_case("codex.exe") || id.eq_ignore_ascii_case("codex")
        || id.eq_ignore_ascii_case("OpenAI.Codex") || id.eq_ignore_ascii_case("OpenAI.Codex_2p2nqsd0c76g0!App")
}

fn playing_key(players: &[Player], current: Option<u64>) -> Option<u64> {
    let mut playing = players.iter().filter(|p| p.playing).map(|p| p.key);
    let first = playing.next()?;
    Some(playing.find(|k| Some(*k) == current).unwrap_or(first))
}

#[test]
fn exact_source_lists_preserve_other_filters() {
    assert!(allowed("Spotify.exe", "spotify, chrome", ""));
    assert!(!allowed("NotSpotify.exe", "spotify", ""));
    assert!(!allowed("Chrome", "chrome", "CHROME.EXE"));
    assert!(!allowed("OpenAI.Codex", "OpenAI.Codex", ""));
    assert!(allowed("Music", " , ", ""));
}

#[test]
fn excludes_codex_as_a_media_source_only() {
    for app in ["OpenAI.Codex_2p2nqsd0c76g0!App", "Codex", r"C:\Apps\CODEX.EXE"] {
        assert!(codex_source(app));
    }
    for app in ["Chrome", "Codex Player", "OpenAI.ChatGPT_2p2nqsd0c76g0!App", "Spotify.exe"] {
        assert!(!codex_source(app));
    }
}

#[test]
fn active_player_beats_a_paused_system_session() {
    let player = |key, playing| Player { key, app: String::new(), playing, can_play_pause: true, can_prev: false, can_next: false };
    let players = [player(1, false), player(2, true), player(3, true)];
    assert_eq!(playing_key(&players, Some(1)), Some(2));
    assert_eq!(playing_key(&players, Some(3)), Some(3));
    assert_eq!(playing_key(&players, None), Some(2));
    assert_eq!(playing_key(&players[..1], Some(1)), None);
}
