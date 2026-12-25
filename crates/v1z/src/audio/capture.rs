use super::Feed;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{DeviceId, ErrorKind, FromSample, Sample, SampleFormat, SizedSample};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

pub const LOOPBACK: bool = cfg!(any(target_os = "macos", windows));
const POLL: Duration = Duration::from_millis(500);

pub fn inputs() -> Vec<(String, String)> {
    let Ok(devices) = cpal::default_host().input_devices() else { return vec![] };
    let mut seen = std::collections::HashSet::new();
    devices
        .filter_map(|d| {
            let id = d.id().ok()?.to_string();
            let name = d.description().ok()?.name().to_string();
            (listed(&id) && seen.insert(id.clone())).then_some((id, name))
        })
        .collect()
}

fn listed(id: &str) -> bool {
    match id.strip_prefix("alsa:") {
        Some(pcm) => matches!(pcm, "default" | "pipewire" | "pulse") || pcm.starts_with("default:CARD="),
        None => true,
    }
}

fn name(device: &cpal::Device) -> String {
    device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "audio device".into())
}

impl Feed {
    pub(super) fn capture(&self, input: Option<&str>) -> anyhow::Result<String> {
        let host = cpal::default_host();
        let (device, config, label) = match input {
            Some(id) => {
                let device = host.device_by_id(&id.parse::<DeviceId>()?).ok_or_else(|| anyhow::anyhow!("input {id} is not connected"))?;
                let config = device.default_input_config()?;
                let label = name(&device);
                (device, config, label)
            }
            None => {
                let device = host.default_output_device().ok_or_else(|| anyhow::anyhow!("no default output device"))?;
                let config = device.default_output_config()?;
                let label = format!("System audio ({})", name(&device));
                (device, config, label)
            }
        };
        let (tx, rx) = mpsc::channel::<String>();
        let channels = config.channels() as usize;
        let stream = match config.sample_format() {
            SampleFormat::F32 => self.build::<f32>(&device, config.config(), channels, tx),
            SampleFormat::I16 => self.build::<i16>(&device, config.config(), channels, tx),
            SampleFormat::I32 => self.build::<i32>(&device, config.config(), channels, tx),
            other => anyhow::bail!("unsupported sample format {other:?}"),
        }?;
        stream.play()?;
        self.named(label.clone());
        self.set_connected(true);
        self.log(format!("audio capture: {label} ({} Hz, {channels} ch, {:?})", config.sample_rate(), config.sample_format()));
        while self.current() {
            match rx.recv_timeout(POLL) {
                Ok(e) => return Ok(format!("audio capture stopped: {e}")),
                Err(RecvTimeoutError::Disconnected) => return Ok("audio capture stopped: stream closed".into()),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
        Ok("switched source".into())
    }

    fn build<T>(&self, device: &cpal::Device, config: cpal::StreamConfig, channels: usize, errors: mpsc::Sender<String>) -> anyhow::Result<cpal::Stream>
    where
        T: SizedSample + Sample,
        i16: FromSample<T>,
    {
        let me = self.clone();
        let stream = device.build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                me.push(data.chunks_exact(channels.max(1)).map(|f| {
                    let l = f[0].to_sample::<i16>();
                    [l, f.get(1).map_or(l, |r| r.to_sample::<i16>())]
                }))
            },
            move |e| {
                if !matches!(e.kind(), ErrorKind::Xrun | ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied) {
                    let _ = errors.send(e.to_string());
                }
            },
            None,
        )?;
        Ok(stream)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn alsa_lists_one_entry_per_card() {
        let ids = ["alsa:null", "alsa:pulse", "alsa:hw:CARD=Loopback,DEV=0", "alsa:default:CARD=Loopback", "alsa:dsnoop:CARD=PCH,DEV=0", "coreaudio:BuiltInMicrophoneDevice"];
        let kept: Vec<&str> = ids.into_iter().filter(|id| super::listed(id)).collect();
        assert_eq!(kept, ["alsa:pulse", "alsa:default:CARD=Loopback", "coreaudio:BuiltInMicrophoneDevice"]);
    }
}
