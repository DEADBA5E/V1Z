use crate::hub::Hub;
use crate::protocol::{Level, LightsStatus};
use dmx::{Controls, Music, Port, Rig, Sender, Universe};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Default)]
pub struct Lights {
    rig: Mutex<Rig>,
    sender: Mutex<Option<Sender>>,
}

impl Lights {
    pub fn advance(&self, seconds: f32) {
        self.rig.lock().unwrap().advance(seconds, Instant::now());
    }

    pub fn connect(&self, hub: &Arc<Hub>, port: impl Port) -> std::io::Result<()> {
        let mut sender = self.sender.lock().unwrap();
        sender.take();
        let (feed, lost) = (hub.clone(), hub.clone());
        *sender = Some(Sender::spawn(
            port,
            move || feed.lights().light(&feed, Instant::now()),
            move |e| {
                lost.log("lights", Level::Warn, format!("lost the DMX adapter: {e}"));
                lost.update(|s| s.lights = LightsStatus::Unplugged);
            },
        )?);
        hub.log("lights", Level::Info, "DMX adapter connected");
        hub.update(|s| s.lights = LightsStatus::Connected);
        Ok(())
    }

    pub fn disconnect(&self) {
        self.sender.lock().unwrap().take();
    }

    fn light(&self, hub: &Hub, now: Instant) -> Universe {
        let (controls, named, follow) = hub.read(|s| (Controls { level: s.lights_level, on: s.lights_on, strobe: s.lights_strobe }, render::art::named_palette(&s.art_palette), s.art_follow));
        let cover = || hub.followed().filter(|_| follow).map(|img| img.palette);
        let palette = named.or_else(cover).or_else(|| render::art::named_palette(render::art::PALETTES[0].0));
        let music = hub.lead().map(|l| Music { beats: l.beats(now), bpm: l.bpm as f32, low: l.levels(now)[0], playing: l.playing });
        let mut rig = self.rig.lock().unwrap();
        rig.paint(palette.as_ref().map_or(&[], |p| p.as_slice()), now);
        rig.light(music, controls, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::State;
    use std::io;
    use std::time::Duration;

    #[derive(Clone, Default)]
    struct Fake(Arc<Mutex<(bool, Vec<Universe>)>>);

    impl Port for Fake {
        fn send(&mut self, universe: &Universe) -> io::Result<()> {
            std::thread::sleep(Duration::from_millis(2));
            let mut fake = self.0.lock().unwrap();
            fake.1.push(*universe);
            if fake.0 { Err(io::ErrorKind::BrokenPipe.into()) } else { Ok(()) }
        }
    }

    impl Fake {
        fn until(&self, what: &str, f: impl Fn(&Universe) -> bool) {
            for _ in 0..1000 {
                if self.0.lock().unwrap().1.last().is_some_and(&f) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            panic!("timed out waiting for {what}: {:?}", self.0.lock().unwrap().1.last().map(|u| u[..14].to_vec()));
        }
    }

    #[test]
    fn lights_follow_the_palette_autopilot_and_the_switch() {
        let (hub, _actions) = Hub::new(State { art_palette: "ice".into(), lights_level: 1.0, lights_on: true, ..Default::default() });
        let port = Fake::default();
        hub.lights().connect(&hub, port.clone()).unwrap();
        assert_eq!(hub.state().lights, LightsStatus::Connected);
        port.until("blue", |u| u[8] > 60 && u[8] > u[6]);
        hub.update(|s| s.art_palette = "ember".into());
        port.until("red", |u| u[6] > 60 && u[6] > u[8]);

        for _ in 0..2 {
            hub.set_preset("a".into(), 0.0);
        }
        std::thread::sleep(Duration::from_millis(50));
        port.until("the same scene without autopilot", |u| u[10] == 0);
        hub.update(|s| s.autopilot = true);
        for _ in 0..2 {
            hub.set_preset("b".into(), 0.0);
        }
        port.until("the magic ball", |u| u[10] == 255);

        hub.update(|s| s.lights_on = false);
        port.until("darkness", |u| *u == [0; 512]);
        hub.update(|s| s.lights_on = true);
        port.until("light", |u| u[6] > 0);
        port.0.lock().unwrap().0 = true;
        for _ in 0..200 {
            if hub.state().lights == LightsStatus::Unplugged {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(hub.state().lights, LightsStatus::Unplugged);
        let again = Fake::default();
        hub.lights().connect(&hub, again.clone()).unwrap();
        again.until("light after a replug", |u| u[6] > 0);
        hub.lights().disconnect();
        again.until("darkness at the end", |u| *u == [0; 512]);
    }
}
