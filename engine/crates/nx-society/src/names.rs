//! Procedural name generation — civilizations, settlements and prophets get
//! names assembled from language-specific syllable tables (each civilization
//! has its own "language", so names drift apart as cultures diverge, in the
//! spirit of The Human Box's invented languages).

use nx_core::rng::Rng;

const SYLLABLE_SETS: [&[&str]; 4] = [
    &["ash", "vel", "tor", "mir", "sal", "kor", "dun", "rah", "ith", "nor", "gan", "vel"],
    &["ka", "tu", "ren", "sha", "mo", "li", "ta", "zen", "hu", "pai", "ri", "to"],
    &["bro", "hild", "gard", "sten", "uf", "rik", "ald", "vig", "run", "dell", "tor", "mar"],
    &["xe", "qui", "na", "tol", "huac", "me", "tzil", "copan", "ix", "ba", "lam", "at"],
];

pub struct Language {
    set: usize,
    /// Preferred endings for settlements of this tongue.
    endings: [&'static str; 3],
}

impl Language {
    pub fn new(rng: &mut Rng) -> Self {
        let set = rng.below(SYLLABLE_SETS.len() as u32) as usize;
        let endings = match set {
            0 => ["vale", "holm", "wick"],
            1 => ["to", "gan", "rei"],
            2 => ["stad", "borg", "fjord"],
            _ => ["can", "tan", "pac"],
        };
        Language { set, endings }
    }

    pub fn civilization_name(&self, rng: &mut Rng) -> String {
        let syll = SYLLABLE_SETS[self.set];
        let n = 2 + rng.below(2);
        let mut name = String::new();
        for i in 0..n {
            let s = syll[rng.below(syll.len() as u32) as usize];
            if i == 0 {
                name.push_str(&s[..1].to_uppercase());
                name.push_str(&s[1..]);
            } else {
                name.push_str(s);
            }
        }
        match rng.below(3) {
            0 => name.push_str(" Dominion"),
            1 => name.push_str(" Accord"),
            _ => {}
        }
        name
    }

    pub fn settlement_name(&self, rng: &mut Rng) -> String {
        let syll = SYLLABLE_SETS[self.set];
        let n = 1 + rng.below(3);
        let mut name = String::new();
        for i in 0..n {
            let s = syll[rng.below(syll.len() as u32) as usize];
            if i == 0 {
                name.push_str(&s[..1].to_uppercase());
                name.push_str(&s[1..]);
            } else {
                name.push_str(s);
            }
        }
        name.push_str(self.endings[rng.below(3) as usize]);
        name
    }

    pub fn prophet_name(&self, rng: &mut Rng) -> String {
        let syll = SYLLABLE_SETS[self.set];
        let mut name = String::new();
        let first = syll[rng.below(syll.len() as u32) as usize];
        name.push_str(&first[..1].to_uppercase());
        name.push_str(&first[1..]);
        name.push_str("a");
        match rng.below(3) {
            0 => name.push_str(" the Seer"),
            1 => name.push_str(" the Speaker"),
            _ => name.push_str(" of the Flame"),
        }
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_distinct_ish_and_deterministic() {
        let mut r = Rng::new(5);
        let l = Language::new(&mut r);
        let a = l.civilization_name(&mut r);
        let b = l.civilization_name(&mut r);
        assert!(!a.is_empty());
        assert!(!b.is_empty());
        let r2 = &mut Rng::new(5);
        let l2 = Language::new(r2);
        assert_eq!(a, l2.civilization_name(r2));
    }
}
