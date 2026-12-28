use std::collections::HashMap;

const STRIKES: u32 = 3;

#[derive(Debug, Default)]
pub struct Cuts {
    bag: Vec<String>,
    names: Vec<String>,
    rested: Option<String>,
    seed: u64,
    strikes: HashMap<String, u32>,
}

mod catalog {
    include!(concat!(env!("OUT_DIR"), "/cuts.rs"));
}

impl Cuts {
    pub fn bundled(seed: u64) -> Self {
        Self::new(catalog::CUTS.iter().map(|n| (*n).into()).collect(), seed)
    }

    fn new(names: Vec<String>, seed: u64) -> Self {
        Self { names, seed: seed | 1, ..Self::default() }
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    pub fn deal(&mut self, showing: &str) -> Option<String> {
        self.rested = None;
        if self.bag.is_empty() {
            let mut good: Vec<String> = self.names.iter().filter(|n| !self.retired(n)).cloned().collect();
            if good.len() > 1 {
                good.retain(|n| n != showing);
            }
            self.bag = good;
        }
        let i = (self.roll() as usize).checked_rem(self.bag.len())?;
        Some(self.bag.swap_remove(i))
    }

    pub fn pick(&mut self, name: &str) -> bool {
        self.strikes.remove(name);
        self.names.iter().any(|n| n == name)
    }

    pub fn retire(&mut self, name: &str) {
        self.strikes.insert(name.into(), STRIKES);
        self.bag.retain(|n| n != name);
    }

    pub fn strike(&mut self, name: &str) -> bool {
        *self.strikes.entry(name.into()).or_default() += 1;
        self.rested = Some(name.into());
        self.retired(name)
    }

    pub fn forgive(&mut self) {
        if let Some(strikes) = self.rested.take().and_then(|name| self.strikes.get_mut(&name)) {
            *strikes = strikes.saturating_sub(1);
        }
    }

    fn retired(&self, name: &str) -> bool {
        self.strikes.get(name).is_some_and(|&n| n >= STRIKES)
    }

    fn roll(&mut self) -> u32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 32) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cuts(names: &[&str]) -> Cuts {
        Cuts::new(names.iter().map(|n| (*n).into()).collect(), 7)
    }

    #[test]
    fn every_cut_plays_before_one_repeats() {
        let mut c = cuts(&["a", "b", "c", "d"]);
        let mut first: Vec<String> = (0..4).map(|_| c.deal("").unwrap()).collect();
        let showing = first[3].clone();
        assert_ne!(c.deal(&showing).unwrap(), showing);
        first.sort();
        assert_eq!(first, ["a", "b", "c", "d"]);
    }

    #[test]
    fn a_cut_is_out_after_three_strikes_until_picked() {
        let mut c = cuts(&["a", "b"]);
        assert_eq!([c.strike("a"), c.strike("a"), c.strike("a")], [false, false, true]);
        assert_eq!([c.deal("b"), c.deal("b")], [Some("b".into()), Some("b".into())]);
        assert!(c.pick("a"));
        assert_eq!(c.deal("b").as_deref(), Some("a"));
    }

    #[test]
    fn nothing_to_deal_once_all_are_retired() {
        let mut c = cuts(&["a"]);
        c.retire("a");
        assert_eq!((c.deal(""), c.pick("gone")), (None, false));
    }

    #[test]
    fn a_strike_is_forgiven_when_the_preset_was_to_blame() {
        let mut c = Cuts::new(vec!["a".into()], 1);
        for _ in 0..STRIKES * 2 {
            assert!(!c.strike("a"));
            c.forgive();
            c.forgive();
        }
        assert_eq!(c.deal(""), Some("a".into()));
    }
}
