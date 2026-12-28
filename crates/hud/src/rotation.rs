use std::time::Instant;

#[derive(Debug)]
pub struct Rotation {
    pub auto: bool,
    pub switch_seconds: f32,
    heard: Option<String>,
    last_switch: Instant,
    track: Option<String>,
}

impl Rotation {
    pub fn new(switch_seconds: f32, now: Instant) -> Self {
        Self { auto: true, switch_seconds, heard: None, last_switch: now, track: None }
    }

    pub fn switched(&mut self, now: Instant) {
        self.last_switch = now;
    }

    pub fn on_track(&self) -> bool {
        self.track.is_some()
    }

    pub fn due(&mut self, now: Instant, track: Option<&str>) -> bool {
        let changed = track.is_some() && self.heard.as_deref() != track;
        if track.is_none() && self.track.is_some() {
            self.last_switch = now;
        }
        self.track = track.map(Into::into);
        if self.track.is_some() {
            self.heard.clone_from(&self.track);
        }
        if !self.auto {
            return false;
        }
        match track {
            Some(_) => changed,
            None => now.duration_since(self.last_switch).as_secs_f32() >= self.switch_seconds,
        }
    }
}

pub fn track_key(now: &crate::protocol::NowPlaying) -> Option<String> {
    (!now.title.is_empty() || !now.artist.is_empty()).then(|| format!("{}\u{1f}{}", now.artist, now.title))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_follows_tracks_when_now_playing_is_known() {
        let t0 = Instant::now();
        let later = |s: u64| t0 + std::time::Duration::from_secs(s);
        let mut r = Rotation::new(30.0, t0);
        assert!(!r.due(later(10), None));
        assert!(r.due(later(31), None), "timer without now-playing");
        r.switched(later(31));
        assert!(r.due(later(32), Some("a")), "a new track switches");
        assert!(!r.due(later(500), Some("a")), "the same track holds its preset");
        assert!(r.due(later(501), Some("b")));
        assert!(!r.due(later(502), None), "the timer restarts when now-playing goes away");
        assert!(!r.due(later(531), None));
        assert!(r.due(later(533), None), "then switches on the timer");
        r.switched(later(533));
        assert!(r.due(later(534), Some("d")));
        assert!(!r.due(later(535), None));
        assert!(!r.due(later(536), Some("d")), "the same track after a dropout keeps its preset");
        r.auto = false;
        assert!(!r.due(later(600), Some("c")));
        r.auto = true;
        assert!(!r.due(later(601), Some("c")), "a track that started while auto was off keeps its preset");
    }
}
