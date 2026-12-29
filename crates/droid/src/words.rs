//! The cut text: the word the type cuts set (SAYLESS unless another is
//! picked), and the phrases kept to pick from. On the droid a phrase is
//! picked from the list; a new one is typed in a browser, where there is a
//! keyboard.

/// The word when nothing else is picked, and the phrase that is never forgotten.
pub const DEFAULT: &str = "SAYLESS";
/// The longest phrase kept, in characters.
pub const LONGEST: usize = 40;
/// How many phrases are kept.
pub const KEPT: usize = 24;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    pub now: String,
    pub phrases: Vec<String>,
}

impl Default for Words {
    fn default() -> Self {
        Self {
            now: DEFAULT.into(),
            phrases: vec![DEFAULT.into()],
        }
    }
}

/// A phrase as it is kept: upper case, one space between words, no control
/// characters, at most `LONGEST` characters. `None` when nothing is left.
pub fn clean(typed: &str) -> Option<String> {
    let words: Vec<String> = typed
        .split_whitespace()
        .map(|w| w.chars().filter(|c| !c.is_control()).collect::<String>())
        .filter(|w| !w.is_empty())
        .collect();
    let phrase: String = words
        .join(" ")
        .to_uppercase()
        .chars()
        .take(LONGEST)
        .collect();
    let phrase = phrase.trim_end().to_owned();
    (!phrase.is_empty()).then_some(phrase)
}

impl Words {
    /// The file's lines: the word on air first, then every phrase.
    pub fn parse(kept: &str) -> Self {
        let mut lines = kept.lines().filter_map(clean);
        let Some(now) = lines.next() else {
            return Self::default();
        };
        let mut words = Self::default();
        for phrase in lines {
            words.keep(phrase);
        }
        words.keep(now.clone());
        words.now = now;
        words
    }

    pub fn format(&self) -> String {
        let mut out = format!("{}\n", self.now);
        for p in &self.phrases {
            out.push_str(p);
            out.push('\n');
        }
        out
    }

    fn keep(&mut self, phrase: String) {
        if self.phrases.contains(&phrase) {
            return;
        }
        self.phrases.push(phrase);
        // the oldest goes first, the default never
        while self.phrases.len() > KEPT {
            self.phrases.remove(1);
        }
    }

    /// Put a kept phrase on air. `false` when it is not one of them.
    pub fn pick(&mut self, phrase: &str) -> bool {
        let known = self.phrases.iter().any(|p| p == phrase);
        if known {
            self.now = phrase.into();
        }
        known
    }

    /// Keep a typed phrase and put it on air. `false` when nothing was typed.
    pub fn add(&mut self, typed: &str) -> bool {
        let Some(phrase) = clean(typed) else {
            return false;
        };
        self.keep(phrase.clone());
        self.now = phrase;
        true
    }

    /// Forget the phrase on air (never the default); the default goes on air.
    pub fn forget(&mut self) -> bool {
        if self.now == DEFAULT {
            return false;
        }
        self.phrases.retain(|p| *p != self.now);
        self.now = DEFAULT.into();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_sayless() {
        let w = Words::default();
        assert_eq!(w.now, "SAYLESS");
        assert_eq!(w.phrases, ["SAYLESS"]);
        assert_eq!(Words::parse(""), w);
        assert_eq!(Words::parse("\n  \n"), w);
    }

    #[test]
    fn a_phrase_is_cleaned() {
        assert_eq!(
            clean("  viva   la\tunderground \n").as_deref(),
            Some("VIVA LA UNDERGROUND")
        );
        assert_eq!(clean(" \u{7} "), None);
        assert_eq!(clean(""), None);
        let long = "x".repeat(100);
        assert_eq!(clean(&long).unwrap().chars().count(), LONGEST);
        // a cut at the limit leaves no trailing space
        let spaced = format!("{} b", "a".repeat(LONGEST - 1));
        assert_eq!(clean(&spaced).unwrap(), "A".repeat(LONGEST - 1));
    }

    #[test]
    fn add_pick_forget() {
        let mut w = Words::default();
        assert!(w.add("viva la underground"));
        assert_eq!(w.now, "VIVA LA UNDERGROUND");
        assert_eq!(w.phrases, ["SAYLESS", "VIVA LA UNDERGROUND"]);
        // typed again: kept once
        assert!(w.add("Viva La Underground"));
        assert_eq!(w.phrases.len(), 2);
        assert!(!w.add("   "));
        assert!(w.pick("SAYLESS"));
        assert_eq!(w.now, "SAYLESS");
        assert!(!w.pick("NOT KEPT"));
        assert_eq!(w.now, "SAYLESS");
        // the default is never forgotten
        assert!(!w.forget());
        assert!(w.pick("VIVA LA UNDERGROUND"));
        assert!(w.forget());
        assert_eq!(w, Words::default());
    }

    #[test]
    fn the_file_round_trips() {
        let mut w = Words::default();
        w.add("one");
        w.add("two");
        w.pick("ONE");
        assert_eq!(w.format(), "ONE\nSAYLESS\nONE\nTWO\n");
        assert_eq!(Words::parse(&w.format()), w);
        // a file naming a word it does not list keeps it all the same
        let odd = Words::parse("three\nSAYLESS\n");
        assert_eq!(odd.now, "THREE");
        assert_eq!(odd.phrases, ["SAYLESS", "THREE"]);
    }

    #[test]
    fn only_so_many_are_kept() {
        let mut w = Words::default();
        for i in 0..KEPT + 5 {
            w.add(&format!("phrase {i}"));
        }
        assert_eq!(w.phrases.len(), KEPT);
        assert_eq!(w.phrases[0], DEFAULT);
        assert_eq!(w.phrases.last().unwrap(), &format!("PHRASE {}", KEPT + 4));
        assert!(!w.phrases.contains(&"PHRASE 0".to_owned()));
    }
}
