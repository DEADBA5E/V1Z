use autopilot::Cuts;

include!(concat!(env!("OUT_DIR"), "/cuts.rs"));

pub fn bundled(seed: u64) -> Cuts {
    Cuts::new(CUTS.iter().map(|n| (*n).into()).collect(), seed)
}
