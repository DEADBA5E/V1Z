use super::Feed;
use std::io::{ErrorKind, Read};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

const POLL: Duration = Duration::from_millis(500);

impl Feed {
    pub(super) fn listen(&self, path: &Path) -> anyhow::Result<String> {
        let stream = UnixStream::connect(path).map_err(|e| anyhow::anyhow!("waiting for recorder PCM at {} ({e})", path.display()))?;
        stream.set_read_timeout(Some(POLL))?;
        self.named("DEADCA7 recorder");
        self.log(format!("recorder PCM connected ({})", path.display()));
        self.set_connected(true);
        Ok(format!("recorder PCM disconnected: {}", self.read(stream)))
    }

    fn read(&self, mut stream: UnixStream) -> String {
        let mut buf = vec![0u8; 16384];
        let mut carry = Vec::new();
        while self.current() {
            let n = match stream.read(&mut buf) {
                Ok(0) => return "closed".into(),
                Ok(n) => n,
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => continue,
                Err(e) => return e.to_string(),
            };
            carry.extend_from_slice(&buf[..n]);
            let frames = carry.len() / 4;
            self.push(carry[..frames * 4].chunks_exact(4).map(|f| [i16::from_le_bytes([f[0], f[1]]), i16::from_le_bytes([f[2], f[3]])]));
            carry.drain(..frames * 4);
        }
        "switched source".into()
    }
}
