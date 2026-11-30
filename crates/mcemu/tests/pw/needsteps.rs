//! A stored proof with the lookups the statement pass's measures make: counts of Number steps,
//! the saved steps a range names, the rounds a collection of saved steps takes, the steps a build
//! executes, and what a skim of the float arguments sees.

use crate::statement::Proof;
use mcpack::library::{Assertion, Step};
use std::collections::BTreeSet;

/// A stored proof with the lookups the measures make.
pub struct Steps<'a> {
    pub p: &'a Proof,
    pub numbers: Vec<usize>,
    pub addr: Vec<u16>,
    hyps: usize,
    refs: usize,
    exec: Vec<Option<usize>>,
}

impl<'a> Steps<'a> {
    pub fn new(p: &'a Proof, a: &Assertion) -> Steps<'a> {
        let mut numbers = vec![0];
        for s in &p.steps {
            numbers.push(numbers[numbers.len() - 1] + usize::from(matches!(s, Step::Number(_))));
        }
        let mut addr = vec![0; p.steps.len()];
        for (at, i) in &p.at {
            addr[*i] = *at;
        }
        Steps {
            p,
            hyps: a.hypotheses.len(),
            refs: a.references.len(),
            numbers,
            addr,
            exec: vec![None; p.saved.len()],
        }
    }

    pub fn count(&self, from: usize, to: usize) -> usize {
        self.numbers[to] - self.numbers[from]
    }

    /// The saved steps the Number steps in `from..to` name.
    pub fn names(&self, from: usize, to: usize) -> Vec<usize> {
        let first = self.hyps + self.refs;
        (from..to)
            .filter_map(|i| match self.p.steps[i] {
                Step::Number(k) if k >= first => Some(k - first),
                _ => None,
            })
            .collect()
    }

    /// The saved steps found round by round: the ones named, then the ones named inside the
    /// entries of the last round that no earlier round found.
    pub fn levels(&self, direct: &BTreeSet<usize>) -> Vec<Vec<usize>> {
        let mut seen = direct.clone();
        let mut level: Vec<usize> = direct.iter().copied().collect();
        let mut out = Vec::new();
        while !level.is_empty() {
            out.push(level.clone());
            let mut next = BTreeSet::new();
            for &s in &level {
                let saved = &self.p.saved[s];
                for t in self.names(saved.start, saved.marker) {
                    if seen.insert(t) {
                        next.insert(t);
                    }
                }
            }
            level = next.into_iter().collect();
        }
        out
    }

    /// Steps executed to build the Number steps in `from..to` when a saved step is built again
    /// from where its entry began.
    pub fn run(&mut self, from: usize, to: usize) -> usize {
        let first = self.hyps + self.refs;
        let mut steps = 0;
        for i in from..to {
            if let Step::Number(k) = self.p.steps[i] {
                steps += 1;
                if k >= first {
                    steps += self.saved_run(k - first);
                }
            }
        }
        steps
    }

    pub fn saved_run(&mut self, s: usize) -> usize {
        if let Some(steps) = self.exec[s] {
            return steps;
        }
        let saved = &self.p.saved[s];
        let steps = self.run(saved.start, saved.marker);
        self.exec[s] = Some(steps);
        steps
    }

    /// The step after which a skim that reads one step ahead stops: the stack holds `floats`
    /// entries and the next step takes none and makes a goal. With the number of steps read.
    pub fn skim(&self, from: usize, to: usize, floats: usize) -> Option<(usize, usize)> {
        let (mut held, mut read) = (0, 0);
        for i in from..to {
            if let Step::Number(_) = self.p.steps[i] {
                held = held - self.p.takes[i] + 1;
                read += 1;
                if held == floats {
                    let next = (i + 1..=to).find(|&j| matches!(self.p.steps[j], Step::Number(_)));
                    let j = next.expect("the goal's own step follows");
                    if self.p.takes[j] == 0 && self.p.makes_goal[j] {
                        return Some((i + 1, read + 1));
                    }
                }
            }
        }
        None
    }

    /// The kind of each Number step in `from..=to` as a skim sees it: how many entries it takes
    /// and whether it makes a goal.
    /// For the saved step `s`: the save markers strictly inside its entry, and whether one of
    /// them saves an entry that begins where it does, which a walk from its begin that stopped at
    /// the first marker with one entry on its stack would stop at.
    pub fn inside(&self, s: usize) -> (usize, bool) {
        let saved = &self.p.saved[s];
        let (mut held, mut markers, mut early) = (0usize, 0, false);
        for i in saved.start..saved.marker {
            match self.p.steps[i] {
                Step::Number(_) => held = held - self.p.takes[i] + 1,
                Step::Save => {
                    markers += 1;
                    early |= held == 1;
                }
            }
        }
        (markers, early)
    }

    pub fn kinds(&self, from: usize, to: usize) -> Vec<u16> {
        let numbers = (from..=to).filter(|&i| matches!(self.p.steps[i], Step::Number(_)));
        let code = |i: usize| (self.p.takes[i] * 2 + usize::from(self.p.makes_goal[i])) as u16;
        numbers.map(code).collect()
    }
}
