use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub struct Display {
    children: Vec<Child>,
    pub name: String,
}

impl Display {
    pub fn spawn() -> anyhow::Result<Self> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() })));
        let socket = format!("v1z-web-{}", std::process::id());
        let log = std::env::temp_dir().join(format!("{socket}.log"));
        let _ = std::fs::remove_file(&log);
        let child = Command::new("weston")
            .args(["--backend=headless", "--renderer=gl", "--xwayland", "--no-config", "--width=64", "--height=64", "--idle-time=0"])
            .arg(format!("--socket={socket}"))
            .arg(format!("--log={}", log.display()))
            .env("XDG_RUNTIME_DIR", &runtime)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| anyhow::anyhow!("weston: {e}"))?;
        let mut display = Self { children: vec![child], name: String::new() };
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let text = std::fs::read_to_string(&log).unwrap_or_default();
            if let Some(name) = text.lines().find_map(|l| l.split_once("xserver listening on display ").map(|(_, d)| d.trim().to_owned())) {
                display.name = name;
                return Ok(display);
            }
            if let Some(status) = display.children[0].try_wait()? {
                anyhow::bail!("weston exited ({status}): {}", text.lines().rev().take(5).collect::<Vec<_>>().join(" | "));
            }
            anyhow::ensure!(Instant::now() < deadline, "weston didn't start Xwayland (see {})", log.display());
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Display {
    fn drop(&mut self) {
        for child in self.children.iter_mut().rev() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
