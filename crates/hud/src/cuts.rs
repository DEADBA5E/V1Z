use autopilot::Cuts;

include!(concat!(env!("OUT_DIR"), "/cuts.rs"));

pub fn bundled(seed: u64) -> Cuts {
    with(vec![], seed)
}

/// The cuts built in, and these beside them.
pub fn with(more: Vec<String>, seed: u64) -> Cuts {
    let names = std::collections::BTreeSet::from_iter(CUTS.iter().map(|n| (*n).to_owned()).chain(more));
    Cuts::new(names.into_iter().collect(), seed)
}
