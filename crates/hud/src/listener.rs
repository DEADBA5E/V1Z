use crate::hub::Hub;
use crate::protocol::Level;
use anyhow::{Context, bail};
use std::io::{BufRead, BufReader};
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

const PORT: u16 = 8791;
const START: Duration = Duration::from_secs(10);

pub struct Listener {
    program: PathBuf,
    mode: String,
    name: Option<String>,
    patience: Duration,
    running: Option<(Child, SocketAddr)>,
}

impl Listener {
    pub fn new(program: PathBuf, mode: &str) -> Self {
        Self { program, mode: mode.into(), name: None, patience: START, running: None }
    }

    pub fn bundled(mode: &str) -> Self {
        let name = format!("l1nk{}", std::env::consts::EXE_SUFFIX);
        let beside = std::env::current_exe().ok().map(|exe| exe.with_file_name(&name)).filter(|p| p.is_file());
        Self::new(beside.unwrap_or_else(|| name.into()), mode)
    }

    pub fn named(self, name: &str) -> Self {
        Self { name: Some(name.into()), ..self }
    }

    pub fn addr(&mut self) -> Option<SocketAddr> {
        let (child, addr) = self.running.as_mut()?;
        matches!(child.try_wait(), Ok(None)).then_some(*addr)
    }

    pub async fn start(&mut self, hub: &Arc<Hub>) -> anyhow::Result<SocketAddr> {
        if let Some(addr) = self.addr() {
            return Ok(addr);
        }
        let port = free_port()?;
        let mut child = Command::new(&self.program)
            .args(["watch", "-link", "-attached", "-upstream", "auto", "-mode", &self.mode, "-addr", &format!(":{port}")])
            .args(self.name.iter().flat_map(|n| ["-name", n]))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("start {}", self.program.display()))?;
        let stderr = child.stderr.take().context("l1nk stderr")?;
        let log = hub.clone();
        std::thread::Builder::new().name("l1nk-log".into()).spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                log.log("l1nk", Level::Info, line.split_once("l1nk: ").map_or(line.as_str(), |(_, text)| text));
            }
        })?;
        let (addr, patience) = (SocketAddr::from((Ipv4Addr::LOCALHOST, port)), self.patience);
        self.running = Some((child, addr));
        let ready = async {
            while self.addr().is_some() {
                if tokio::net::TcpStream::connect(addr).await.is_ok() {
                    return Ok(addr);
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            bail!("l1nk stopped as it started")
        };
        let started = tokio::time::timeout(patience, ready).await.context("l1nk never served its feed").flatten();
        if started.is_err() {
            self.stop();
        }
        started
    }

    fn stop(&mut self) {
        if let Some((mut child, _)) = self.running.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn free_port() -> anyhow::Result<u16> {
    let any = |port| TcpListener::bind((Ipv4Addr::UNSPECIFIED, port));
    Ok(any(PORT).or_else(|_| any(0)).context("find a port for l1nk")?.local_addr()?.port())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::protocol::State;
    use std::os::unix::fs::PermissionsExt;

    fn listener(name: &str, script: &str) -> Listener {
        let path = std::env::temp_dir().join(format!("v1z-{name}-{}", std::process::id()));
        std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        Listener { patience: Duration::from_millis(500), ..Listener::new(path, "cdj") }
    }

    #[tokio::test]
    async fn gives_up_on_a_listener_that_never_serves() {
        let (hub, _actions) = Hub::new(State::default());
        for (mut l, want) in [
            (listener("hangs", "exec cat > /dev/null"), "never served"),
            (listener("exits", "exit 1"), "stopped as it started"),
            (Listener::new("/nonexistent/l1nk".into(), "cdj"), "start /nonexistent/l1nk"),
        ] {
            let e = format!("{:#}", l.start(&hub).await.unwrap_err());
            assert!(e.contains(want), "{e}");
            assert_eq!(l.addr(), None);
        }
    }
}
