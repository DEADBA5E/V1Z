//! What a signed-in Spotify account is playing, and its cover.

use crate::sync::request;
use hud::{Hub, Level};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const NOW: &str = "https://api.spotify.com/v1/me/player/currently-playing";
const TOKEN: &str = "https://accounts.spotify.com/api/token";
const LOGIN: &str = "spotify.json";
const ANSWER: Option<Duration> = Some(Duration::from_secs(10));
const POLL: Duration = Duration::from_secs(4);
const SOONEST: Duration = Duration::from_secs(1);
const SIGNED_OUT: Duration = Duration::from_secs(2);
const TROUBLE: Duration = Duration::from_secs(30);
const COVER_WIDTH: u32 = 640;

static SONG: Mutex<Option<Arc<Song>>> = Mutex::new(None);

#[derive(Clone)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art: String,
    pub cover: Option<Arc<render::art::Image>>,
}

#[derive(Serialize, Deserialize)]
struct Login {
    client_id: String,
    refresh_token: String,
}

#[derive(Deserialize)]
struct Grant {
    access_token: String,
    expires_in: u64,
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct Playing {
    is_playing: bool,
    progress_ms: Option<u64>,
    item: Option<Item>,
}

#[derive(Deserialize)]
struct Item {
    name: String,
    duration_ms: u64,
    #[serde(default)]
    artists: Vec<Named>,
    album: Option<Album>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

#[derive(Deserialize)]
struct Album {
    name: String,
    #[serde(default)]
    images: Vec<Picture>,
}

#[derive(Deserialize)]
struct Picture {
    url: String,
    width: Option<u32>,
}

impl Playing {
    fn wait(&self) -> Duration {
        let left = self.item.as_ref().zip(self.progress_ms).map(|(item, at)| item.duration_ms.saturating_sub(at));
        left.map_or(POLL, |ms| Duration::from_millis(ms + 500).clamp(SOONEST, POLL))
    }
}

impl Album {
    fn cover(&self) -> Option<&str> {
        self.images
            .iter()
            .min_by_key(|p| p.width.unwrap_or(COVER_WIDTH).abs_diff(COVER_WIDTH))
            .map(|p| p.url.as_str())
    }
}

fn art_key(url: &str) -> Option<&str> {
    url.rsplit('/').next().filter(|key| hud::valid_art(key))
}

pub fn song() -> Option<Arc<Song>> {
    SONG.lock().unwrap().clone()
}

/// A login pushed into `inbox` is moved to `private`, where only the app can read it.
pub fn start(hub: Arc<Hub>, inbox: &Path, private: &Path) -> std::io::Result<()> {
    let mut account = Account {
        hub,
        pushed: inbox.join(LOGIN),
        kept: private.join(LOGIN),
        access: None,
    };
    std::thread::Builder::new().name("spotify".into()).spawn(move || {
        let mut trouble = String::new();
        loop {
            let wait = match account.poll() {
                Ok(wait) => {
                    trouble.clear();
                    wait
                }
                Err(e) => {
                    let said = format!("{e:#}");
                    if said != trouble {
                        eprintln!("deadsh0w: spotify: {said}");
                        account.hub.log("spotify", Level::Warn, said.clone());
                        trouble = said;
                    }
                    TROUBLE
                }
            };
            std::thread::sleep(wait);
        }
    })?;
    Ok(())
}

struct Account {
    hub: Arc<Hub>,
    pushed: PathBuf,
    kept: PathBuf,
    access: Option<(String, Instant)>,
}

impl Account {
    fn poll(&mut self) -> anyhow::Result<Duration> {
        self.adopt()?;
        if !self.kept.exists() {
            *SONG.lock().unwrap() = None;
            return Ok(SIGNED_OUT);
        }
        let token = self.token()?;
        let (status, body) = request("GET", NOW, &[("Authorization", format!("Bearer {token}"))], &[], ANSWER)?;
        match status {
            200 => {
                let playing: Playing = serde_json::from_slice(&body)?;
                let wait = playing.wait();
                self.show(playing);
                Ok(wait)
            }
            204 => {
                *SONG.lock().unwrap() = None;
                Ok(POLL)
            }
            401 => {
                self.access = None;
                anyhow::bail!("the access token was refused")
            }
            _ => anyhow::bail!("now playing answered HTTP {status}"),
        }
    }

    fn adopt(&mut self) -> anyhow::Result<()> {
        let Ok(text) = std::fs::read(&self.pushed) else { return Ok(()) };
        std::fs::remove_file(&self.pushed)?;
        self.keep(&serde_json::from_slice(&text)?)?;
        self.access = None;
        self.hub.log("spotify", Level::Info, "signed in");
        Ok(())
    }

    fn keep(&self, login: &Login) -> anyhow::Result<()> {
        let new = self.kept.with_extension("new");
        std::fs::write(&new, serde_json::to_vec(login)?)?;
        Ok(std::fs::rename(new, &self.kept)?)
    }

    fn token(&mut self) -> anyhow::Result<String> {
        if let Some((token, until)) = &self.access
            && Instant::now() < *until
        {
            return Ok(token.clone());
        }
        let mut login: Login = serde_json::from_slice(&std::fs::read(&self.kept)?)?;
        let form = format!(
            "grant_type=refresh_token&refresh_token={}&client_id={}",
            crate::sync::pct(&login.refresh_token),
            crate::sync::pct(&login.client_id)
        );
        let headers = [("Content-Type", "application/x-www-form-urlencoded".to_owned())];
        let (status, body) = request("POST", TOKEN, &headers, form.as_bytes(), ANSWER)?;
        if status == 400 {
            std::fs::remove_file(&self.kept)?;
            anyhow::bail!("the sign-in was refused: sign in again");
        }
        anyhow::ensure!(status == 200, "signing in answered HTTP {status}");
        let grant: Grant = serde_json::from_slice(&body)?;
        if let Some(next) = grant.refresh_token {
            login.refresh_token = next;
            self.keep(&login)?;
        }
        let until = Instant::now() + Duration::from_secs(grant.expires_in.saturating_sub(60));
        self.access = Some((grant.access_token.clone(), until));
        Ok(grant.access_token)
    }

    fn show(&self, playing: Playing) {
        let Some(item) = playing.item.filter(|_| playing.is_playing) else {
            *SONG.lock().unwrap() = None;
            return;
        };
        let url = item.album.as_ref().and_then(Album::cover);
        let art = url.and_then(art_key).unwrap_or_default().to_owned();
        let last = song();
        let held = last.as_ref().filter(|s| s.art == art).and_then(|s| s.cover.clone());
        let cover = held.or_else(|| {
            let url = url.filter(|_| !art.is_empty())?;
            match self.cover(url, &art) {
                Ok(img) => Some(Arc::new(img)),
                Err(e) => {
                    self.hub.log("spotify", Level::Warn, format!("cover: {e:#}"));
                    None
                }
            }
        });
        if last.is_none_or(|s| s.title != item.name) {
            self.hub.log("spotify", Level::Info, format!("playing {}", item.name));
        }
        *SONG.lock().unwrap() = Some(Arc::new(Song {
            title: item.name,
            artist: item.artists.into_iter().map(|a| a.name).collect::<Vec<_>>().join(", "),
            album: item.album.map(|a| a.name).unwrap_or_default(),
            art,
            cover,
        }));
    }

    fn cover(&self, url: &str, key: &str) -> anyhow::Result<render::art::Image> {
        let bytes = match self.hub.art().get(key) {
            Some(bytes) => bytes,
            None => {
                let (status, body) = request("GET", url, &[], &[], ANSWER)?;
                anyhow::ensure!(status == 200, "HTTP {status}");
                let bytes: Arc<[u8]> = body.into();
                self.hub.art().put(key, bytes.clone())?;
                bytes
            }
        };
        render::art::decode(&bytes, &Path::new("now").join(key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(progress: u64) -> Playing {
        serde_json::from_value(serde_json::json!({
            "is_playing": true, "progress_ms": progress,
            "item": {"name": "Song", "duration_ms": 200_000, "artists": [{"name": "A"}], "album": {"name": "B", "images": [
                {"url": "https://i.scdn.co/image/ab67616d00001e02", "width": 300},
                {"url": "https://i.scdn.co/image/ab67616d0000b273", "width": 640}]}}
        }))
        .unwrap()
    }

    #[test]
    fn the_largest_cover_is_named_by_its_image_id() {
        let p = playing(0);
        let url = p.item.as_ref().unwrap().album.as_ref().unwrap().cover().unwrap();
        assert_eq!(art_key(url), Some("ab67616d0000b273"));
        assert_eq!(art_key("https://i.scdn.co/image/../x"), None);
    }

    #[test]
    fn a_song_about_to_end_is_asked_after_sooner() {
        assert_eq!(playing(0).wait(), POLL);
        assert_eq!(playing(198_000).wait(), Duration::from_millis(2500));
        assert_eq!(playing(200_000).wait(), SOONEST);
    }

    #[test]
    fn a_pushed_login_is_moved_out_of_the_shared_folder() {
        let dir = std::env::temp_dir().join(format!("v1z-spotify-{}", std::process::id()));
        let (inbox, private) = (dir.join("in"), dir.join("private"));
        std::fs::create_dir_all(&inbox).unwrap();
        std::fs::create_dir_all(&private).unwrap();
        std::fs::write(inbox.join(LOGIN), r#"{"client_id":"c","refresh_token":"r"}"#).unwrap();
        let (hub, _actions) = Hub::new(Default::default());
        let mut account = Account { hub, pushed: inbox.join(LOGIN), kept: private.join(LOGIN), access: None };
        account.adopt().unwrap();
        assert!(!inbox.join(LOGIN).exists());
        let kept: Login = serde_json::from_slice(&std::fs::read(private.join(LOGIN)).unwrap()).unwrap();
        assert_eq!(kept.refresh_token, "r");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
