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
    running: Option<(Child, SocketAddr)>,
}

impl Listener {
    pub fn new(program: PathBuf, mode: &str) -> Self {
        Self { program, mode: mode.into(), running: None }
    }

    pub fn bundled(mode: &str) -> Self {
        let name = format!("l1nk{}", std::env::consts::EXE_SUFFIX);
        let beside = std::env::current_exe().ok().map(|exe| exe.with_file_name(&name)).filter(|p| p.is_file());
        Self::new(beside.unwrap_or_else(|| name.into()), mode)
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
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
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
        tokio::time::timeout(START, ready).await.context("l1nk never served its feed")?
    }
}

fn free_port() -> anyhow::Result<u16> {
    let any = |port| TcpListener::bind((Ipv4Addr::UNSPECIFIED, port));
    Ok(any(PORT).or_else(|_| any(0)).context("find a port for l1nk")?.local_addr()?.port())
}
