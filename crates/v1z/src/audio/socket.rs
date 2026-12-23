use super::Pcm;
use std::io::Read;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

impl Pcm {
    pub fn listen(path: PathBuf, log: impl Fn(String) + Send + 'static) -> Arc<Self> {
        let pcm = Self::new();
        let me = pcm.clone();
        std::thread::Builder::new()
            .name("pcm".into())
            .spawn(move || {
                let mut waiting = false;
                loop {
                    match UnixStream::connect(&path) {
                        Ok(stream) => {
                            log(format!("recorder PCM connected ({})", path.display()));
                            waiting = false;
                            me.set_connected(true);
                            let reason = me.read(stream);
                            me.set_connected(false);
                            log(format!("recorder PCM disconnected: {reason}"));
                        }
                        Err(e) if !waiting => {
                            log(format!("waiting for recorder PCM at {} ({e}); using the test pulse", path.display()));
                            waiting = true;
                        }
                        Err(_) => {}
                    }
                    std::thread::sleep(Duration::from_secs(1));
                }
            })
            .expect("spawn pcm thread");
        pcm
    }

    fn read(&self, mut stream: UnixStream) -> String {
        let mut buf = vec![0u8; 16384];
        let mut carry = Vec::new();
        loop {
            let n = match stream.read(&mut buf) {
                Ok(0) => return "closed".into(),
                Ok(n) => n,
                Err(e) => return e.to_string(),
            };
            carry.extend_from_slice(&buf[..n]);
            let frames = carry.len() / 4;
            self.push(carry[..frames * 4].chunks_exact(4).map(|f| [i16::from_le_bytes([f[0], f[1]]), i16::from_le_bytes([f[2], f[3]])]));
            carry.drain(..frames * 4);
        }
    }
}
