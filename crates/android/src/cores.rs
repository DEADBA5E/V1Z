//! Keep the render loop off the slow cores. A phone has clusters of cores of
//! different speeds, and the scheduler is free to run a thread on the
//! slowest: a frame's work then takes half again as long. The loop's thread
//! asks for every core faster than the slowest cluster, and a raised
//! priority, and leaves the rest to the scheduler.

/// Each core's top speed in kHz, from sysfs; empty when it cannot be read.
fn speeds() -> Vec<u64> {
    (0..64)
        .map_while(|cpu| {
            std::fs::read_to_string(format!(
                "/sys/devices/system/cpu/cpu{cpu}/cpufreq/cpuinfo_max_freq"
            ))
            .ok()
            .and_then(|s| s.trim().parse().ok())
        })
        .collect()
}

/// The cores to run on: every one faster than the slowest, or none to say
/// "leave it alone" (all the same speed, or unreadable).
pub fn fast(speeds: &[u64]) -> Vec<usize> {
    let Some(&slowest) = speeds.iter().min() else {
        return vec![];
    };
    let fast: Vec<usize> = (0..speeds.len()).filter(|&i| speeds[i] > slowest).collect();
    if fast.len() == speeds.len() {
        vec![]
    } else {
        fast
    }
}

/// Ask for the fast cores and a display thread's priority, for the calling
/// thread. Says what it did, for the log.
pub fn prefer_fast() -> String {
    let speeds = speeds();
    let cores = fast(&speeds);
    if cores.is_empty() {
        return "cores: left to the scheduler".into();
    }
    let (pinned, raised) = ask(&cores);
    format!(
        "cores: render loop on {cores:?} of {} ({}), priority {}",
        speeds.len(),
        if pinned { "pinned" } else { "refused" },
        if raised { "raised" } else { "refused" }
    )
}

/// The two requests, for the calling thread: (affinity taken, priority taken).
#[cfg(any(target_os = "android", target_os = "linux"))]
fn ask(cores: &[usize]) -> (bool, bool) {
    // ! Safety: plain syscalls on this thread with a set built on the stack.
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        for &c in cores {
            libc::CPU_SET(c, &mut set);
        }
        let pinned = libc::sched_setaffinity(0, size_of::<libc::cpu_set_t>(), &set) == 0;
        // -10 is what Android gives a thread that draws the display
        let raised = libc::setpriority(libc::PRIO_PROCESS, 0, -10) == 0;
        (pinned, raised)
    }
}

/// Elsewhere (the host the phone crate is type-checked on) nothing is asked.
#[cfg(not(any(target_os = "android", target_os = "linux")))]
fn ask(_cores: &[usize]) -> (bool, bool) {
    (false, false)
}

#[cfg(test)]
mod tests {
    use super::fast;

    #[test]
    fn the_slowest_cluster_is_left_out() {
        // a Tensor G4: four little, three mid, one big
        let g4 = [
            1950000, 1950000, 1950000, 1950000, 2600000, 2600000, 2600000, 3105000,
        ];
        assert_eq!(fast(&g4), vec![4, 5, 6, 7]);
        // all alike, or unknown: nothing asked for
        assert!(fast(&[2000000; 8]).is_empty());
        assert!(fast(&[]).is_empty());
    }
}
