use super::Pcm;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use std::sync::{Arc, mpsc};
use std::time::Duration;

impl Pcm {
    pub fn capture(device: Option<String>, log: impl Fn(String) + Send + 'static) -> Arc<Self> {
        let pcm = Self::new();
        let me = pcm.clone();
        std::thread::Builder::new()
            .name("pcm".into())
            .spawn(move || {
                let mut last = String::new();
                loop {
                    let reason = match me.stream(device.as_deref(), &log) {
                        Ok(reason) => reason,
                        Err(e) => format!("{e:#}"),
                    };
                    me.set_connected(false);
                    if reason != last {
                        log(format!("audio capture stopped: {reason}; using the test pulse"));
                        last = reason;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
            })
            .expect("spawn pcm thread");
        pcm
    }

    fn stream(self: &Arc<Self>, wanted: Option<&str>, log: &impl Fn(String)) -> anyhow::Result<String> {
        let host = cpal::default_host();
        let (device, config, loopback) = match wanted {
            Some(name) => {
                let needle = name.to_lowercase();
                let found = host.input_devices()?.find(|d| d.to_string().to_lowercase().contains(&needle));
                let Some(device) = found else {
                    let names: Vec<String> = host.input_devices()?.map(|d| d.to_string()).collect();
                    anyhow::bail!("no input device matches {name:?} (inputs: {})", names.join(", "));
                };
                let config = device.default_input_config()?;
                (device, config, false)
            }
            None => {
                let device = host.default_output_device().ok_or_else(|| anyhow::anyhow!("no default output device"))?;
                let config = device.default_output_config()?;
                (device, config, true)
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
        self.set_connected(true);
        let how = if loopback { "loopback of" } else { "input" };
        log(format!("audio capture: {how} {device} ({} Hz, {channels} ch, {:?})", config.sample_rate(), config.sample_format()));
        Ok(rx.recv().unwrap_or_else(|_| "stream closed".into()))
    }

    fn build<T>(self: &Arc<Self>, device: &cpal::Device, config: cpal::StreamConfig, channels: usize, errors: mpsc::Sender<String>) -> anyhow::Result<cpal::Stream>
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
                let _ = errors.send(e.to_string());
            },
            None,
        )?;
        Ok(stream)
    }
}
