//! What a service does not like, learned from its complaints.
//!
//! Services that speak the same language differ in what they accept, and change it from one model to the next. We ask
//! for everything that makes an answer quick and well-formed. If a service complains, the thing that it names is
//! replaced by the next best, and it is remembered for as long as the program runs.

use std::sync::{Mutex, PoisonError};

/// One thing that can be asked for in several ways, the best first. Behind the last one it is left out.
#[derive(Debug, Clone, Copy)]
pub struct Wish {
    /// How services call it when they complain about it.
    pub names: &'static [&'static str],
    /// In how many ways it can be asked for.
    pub ways: u8,
}

/// Which way of each wish is the one to use now.
#[derive(Debug)]
pub struct Manners {
    wishes: &'static [Wish],
    ways: Mutex<Vec<u8>>,
}

impl Manners {
    /// Begins with the best way of everything. `skip` leaves out the first ways of a wish that are known not to
    /// work.
    pub fn new(wishes: &'static [Wish], skip: &[u8]) -> Self {
        let ways = wishes.iter().enumerate().map(|(index, _)| skip.get(index).copied().unwrap_or_default());
        Self { wishes, ways: Mutex::new(ways.collect()) }
    }

    /// The way to use for each wish. As many as the wish has ways: leave it out.
    pub fn ways(&self) -> Vec<u8> {
        self.ways.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The service has complained about a question that was asked like this. Says whether it is worth asking again.
    pub fn learn(&self, complaint: &str, asked: &[u8]) -> bool {
        let complaint = complaint.to_lowercase();
        let mut ways = self.ways.lock().unwrap_or_else(PoisonError::into_inner);
        if *ways != asked {
            // Somebody else has learned something in the meantime.
            return true;
        }
        let left = |index: &usize| ways[*index] < self.wishes[*index].ways;
        let named = |index: &usize| self.wishes[*index].names.iter().any(|name| complaint.contains(name));
        let all = || (0..self.wishes.len()).filter(left);
        let Some(index) = all().find(named) else { return false };
        ways[index] += 1;
        tracing::debug!(
            wish = self.wishes[index].names[0],
            way = ways[index],
            "the service wants it differently"
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WISHES: &[Wish] = &[
        Wish { names: &["response_format", "json_schema"], ways: 2 },
        Wish { names: &["temperature"], ways: 1 },
    ];

    #[test]
    fn only_what_is_complained_about_changes() {
        let manners = Manners::new(WISHES, &[]);
        assert!(manners.learn("Unsupported parameter: 'temperature'", &[0, 0]));
        assert_eq!(manners.ways(), [0, 1]);
        assert!(manners.learn("json_schema is not supported", &[0, 1]));
        assert!(manners.learn("invalid response_format", &[1, 1]));
        assert_eq!(manners.ways(), [2, 1]);
        assert!(!manners.learn("invalid response_format", &[2, 1]), "there is nothing left to try");
    }

    #[test]
    fn a_complaint_about_something_else_is_final() {
        assert!(!Manners::new(WISHES, &[]).learn("the prompt is too long", &[0, 0]));
    }
}
