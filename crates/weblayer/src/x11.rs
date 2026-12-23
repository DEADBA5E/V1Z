use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub struct Display {
    children: Vec<Child>,
    pub name: String,
}

impl Display {
    pub fn spawn() -> anyhow::Result<Self> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() })));
        let n = (90..100).find(|n| !Path::new(&format!("/tmp/.X11-unix/X{n}")).exists() && !Path::new(&format!("/tmp/.X{n}-lock")).exists()).ok_or_else(|| anyhow::anyhow!("no free X display in :90-:99"))?;
        let socket = format!("v1z-web-{n}");
        let mut display = Self { children: vec![], name: format!(":{n}") };
        display.children.push(
            Command::new("weston")
                .args(["--backend=headless", "--renderer=gl", "--shell=kiosk", "--no-config", "--width=64", "--height=64", "--idle-time=0"])
                .arg(format!("--socket={socket}"))
                .env("XDG_RUNTIME_DIR", &runtime)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| anyhow::anyhow!("weston: {e}"))?,
        );
        wait_for(&runtime.join(&socket), "weston")?;
        display.children.push(
            Command::new("Xwayland")
                .args([display.name.as_str(), "-noreset", "-nolisten", "tcp"])
                .env("XDG_RUNTIME_DIR", &runtime)
                .env("WAYLAND_DISPLAY", &socket)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| anyhow::anyhow!("Xwayland: {e}"))?,
        );
        wait_for(Path::new(&format!("/tmp/.X11-unix/X{n}")), "Xwayland")?;
        Ok(display)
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

fn wait_for(path: &Path, what: &str) -> anyhow::Result<()> {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !path.exists() {
        anyhow::ensure!(Instant::now() < deadline, "{what} didn't start ({} missing)", path.display());
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}
