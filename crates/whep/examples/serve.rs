//! Serve ffmpeg's test pattern at http://localhost:8889/live/ — the page and
//! the WHEP endpoint, as the Android app will.
//!
//!     cargo run --release --example serve [addr] [advertised-ip]

#[path = "../tests/support/pattern.rs"]
mod pattern;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let addr = args
        .next()
        .unwrap_or_else(|| "0.0.0.0:8889".into())
        .parse()?;
    let ip = args.next().map(|ip| ip.parse()).transpose()?;
    let units = pattern::encode("1280x720", 10, "4M");
    let opts = whep::Options {
        ip,
        ..Default::default()
    };
    let (feed, bound) = whep::spawn_bound(addr, opts)?;
    println!(
        "serving http://localhost:{}/live/?controls=false&muted=true&autoplay=true (media on udp {})",
        bound.port(),
        feed.udp_port().unwrap_or(0)
    );
    let stats = feed.clone();
    std::thread::spawn(move || {
        let mut last = usize::MAX;
        loop {
            let now = stats.viewers();
            if now != last {
                println!("viewers: {now}");
                last = now;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    });
    pattern::play(&feed, &units, || false);
    Ok(())
}
