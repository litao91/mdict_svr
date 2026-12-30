//! A headword belongs to a particular dictionary. Search history also keeps
//! the prefix so returning to a suggestion restores its neighbours.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Lookup {
    pub dictionary: String,
    pub word: String,
}

impl Lookup {
    pub fn matches(&self, dictionary: &str, word: &str) -> bool {
        self.dictionary == dictionary && self.word == word
    }
}

#[derive(Clone, Debug)]
pub struct Visit {
    pub target: Lookup,
    pub prefix: String,
    pub snapback: Option<String>,
}

impl From<Lookup> for Visit {
    fn from(target: Lookup) -> Self {
        Self {
            prefix: target.word.clone(),
            target,
            snapback: None,
        }
    }
}

#[derive(Default)]
pub struct History {
    visits: Vec<Visit>,
    current: usize,
}

impl History {
    const LIMIT: usize = 50;

    pub fn record(&mut self, visit: Visit) {
        if let Some(here) = self.visits.get_mut(self.current)
            && here.target == visit.target
        {
            // Replaying history must preserve forward navigation.
            *here = visit;
            return;
        }
        self.visits.truncate(self.current + 1);
        self.visits.push(visit);
        if self.visits.len() > Self::LIMIT {
            self.visits.remove(0);
        }
        self.current = self.visits.len() - 1;
    }

    pub fn can_move(&self, delta: isize) -> bool {
        self.current
            .checked_add_signed(delta)
            .is_some_and(|i| i < self.visits.len())
    }

    pub fn step(&mut self, delta: isize) -> Option<Visit> {
        let i = self.current.checked_add_signed(delta)?;
        let visit = self.visits.get(i)?.clone();
        self.current = i;
        Some(visit)
    }

    pub fn recent(&self) -> Vec<&Lookup> {
        let mut result = Vec::new();
        for visit in self.visits.iter().rev() {
            if !result.contains(&&visit.target) {
                result.push(&visit.target);
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup(dictionary: &str, word: &str) -> Lookup {
        Lookup {
            dictionary: dictionary.to_string(),
            word: word.to_string(),
        }
    }

    #[test]
    fn restores_dictionary_prefix_and_return_link_for_the_same_headword() {
        let mut history = History::default();
        let cambridge = lookup("CALD4", "apple juice");
        let oxford = lookup("OALD9", "apple juice");
        history.record(Visit {
            target: cambridge.clone(),
            prefix: "apple".into(),
            snapback: Some("fruit".into()),
        });
        history.record(oxford.clone().into());
        let restored = history.step(-1).unwrap();
        assert_eq!(restored.target, cambridge);
        assert_eq!(restored.prefix, "apple");
        assert_eq!(restored.snapback.as_deref(), Some("fruit"));
        history.record(restored);
        assert_eq!(history.step(1).unwrap().target, oxford);
        assert_eq!(history.recent(), [&oxford, &cambridge]);
    }

    #[test]
    fn new_lookups_replace_the_forward_branch_and_recent_words_are_unique() {
        let mut history = History::default();
        let apple = lookup("", "apple");
        let pear = lookup("", "pear");
        for target in [&apple, &pear, &apple, &pear] {
            history.record(target.clone().into());
        }
        history.step(-1).unwrap();
        let cherry = lookup("果物", "さくらんぼ");
        history.record(cherry.clone().into());
        assert!(!history.can_move(1));
        assert_eq!(history.recent(), [&cherry, &apple, &pear]);
        for i in 0..History::LIMIT + 5 {
            history.record(lookup("", &i.to_string()).into());
        }
        assert_eq!(history.recent().len(), History::LIMIT);
        assert!(history.step(-(History::LIMIT as isize)).is_none());
        assert_eq!(history.step(-1).unwrap().target.word, "53");
    }
}
