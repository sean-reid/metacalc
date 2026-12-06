use super::{Act, Logged, Step, Trial};
use crate::catalog::Catalog;
use crate::error::Error;
use crate::session::GoalId;
use mcpack::mm::Kind;
use std::rc::Rc;

const MAGIC: &[u8; 4] = b"MCTP";
const VERSION: u8 = 1;
const HEADER: usize = 16;
const STEP: usize = 3;
const MAKES: usize = HEADER + STEP * 96;
const NO_GOAL: u8 = 0xff;
const FIRST: u8 = 0x80;
const CLOSE: u16 = 0x4000;
const NUMBER: u16 = 0x3fff;

/// Why saved bytes do not open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saved {
    Length,
    Magic,
    Version,
    /// Written against another library.
    Library,
    Sum,
    /// The theorem's number is not a theorem of the library.
    Theorem,
    /// A step whose tag is 10 or 11.
    Tag(usize),
    /// A group's first step lacks the mark.
    GroupMark,
    /// The step at this position does not replay, for this reason.
    Replay(usize, Box<Error>),
}

fn sum(bytes: &[u8]) -> u16 {
    bytes
        .iter()
        .fold(0u16, |acc, &b| acc.wrapping_add(u16::from(b)))
}

impl Trial<'_> {
    /// The saved form. Header, 16 bytes: "MCTP", the version (1), the library's checksum (4),
    /// the theorem's number in the library (2), the goal on screen (1, FFh for none), the step
    /// count (2) and a 16-bit sum of every other byte, the integers little-endian. Then 3 bytes
    /// a step: the goal's id with 80h set on the first step of a group, and a word whose top two
    /// bits are 00 for an apply, then the assertion's number, and 01 for a close, then the
    /// hypothesis's index among the theorem's essential hypotheses.
    pub fn save(&self, on_screen: Option<GoalId>) -> Vec<u8> {
        let cat = self.catalog();
        let number = cat
            .number(self.session.theorem())
            .expect("a trial is on a theorem of its catalog");
        let mut out = Vec::with_capacity(HEADER + STEP * self.log.len());
        out.extend(MAGIC);
        out.push(VERSION);
        out.extend(cat.library().to_le_bytes());
        out.extend((number as u16).to_le_bytes());
        out.push(on_screen.map_or(NO_GOAL, |g| g as u8));
        out.extend((self.log.len() as u16).to_le_bytes());
        out.extend([0, 0]);
        for l in &self.log {
            out.push(l.step.goal as u8 | if l.first { FIRST } else { 0 });
            let word = match l.step.act {
                Act::Apply(a) => cat.number(a).expect("a step applies an assertion") as u16,
                Act::Close(h) => {
                    let index = self.session.hyps.iter().position(|p| p.0 == h);
                    CLOSE | index.expect("a step closes with a hypothesis") as u16
                }
            };
            out.extend(word.to_le_bytes());
        }
        let check = sum(&out[..14]).wrapping_add(sum(&out[HEADER..]));
        out[14..16].copy_from_slice(&check.to_le_bytes());
        out
    }

    /// The library checksum saved bytes were written against, when they are long enough to hold
    /// a header. Nothing else about them is checked.
    pub fn saved_library(bytes: &[u8]) -> Option<u32> {
        let word = bytes.get(5..9).filter(|_| bytes.len() >= HEADER)?;
        Some(u32::from_le_bytes([word[0], word[1], word[2], word[3]]))
    }

    /// The step count the header holds, when the bytes are long enough to hold a header. Nothing
    /// else about them is checked.
    pub fn saved_count(bytes: &[u8]) -> Option<usize> {
        let word = bytes.get(12..14).filter(|_| bytes.len() >= HEADER)?;
        Some(usize::from(u16::from_le_bytes([word[0], word[1]])))
    }

    /// The bytes a header and `count` steps take.
    pub fn saved_size(count: usize) -> usize {
        HEADER + STEP * count
    }

    /// The size the calculator makes the AppVar at, the most a saved proof can be.
    pub fn saved_room() -> usize {
        MAKES
    }

    /// The saved bytes with the room the calculator makes the AppVar at cut off. Bytes longer than
    /// the header and its counted steps and at most 304 long give that many bytes; any other
    /// bytes come back as they are. Nothing else about them is checked.
    pub fn saved_steps(bytes: &[u8]) -> &[u8] {
        let Some(count) = Trial::saved_count(bytes) else {
            return bytes;
        };
        let counted = Trial::saved_size(count);
        if counted < bytes.len() && bytes.len() <= MAKES {
            &bytes[..counted]
        } else {
            bytes
        }
    }

    /// Opens saved bytes by replaying their steps. Also gives the goal that was on screen,
    /// which may no longer be open.
    pub fn open<'a>(
        catalog: Rc<Catalog<'a>>,
        bytes: &[u8],
    ) -> Result<(Trial<'a>, Option<GoalId>), Error> {
        Trial::open_with(catalog, bytes, true)
    }

    /// `open` with the finish switched on or off before the steps replay.
    #[doc(hidden)]
    pub fn open_with<'a>(
        catalog: Rc<Catalog<'a>>,
        bytes: &[u8],
        finish: bool,
    ) -> Result<(Trial<'a>, Option<GoalId>), Error> {
        let saved = |s| Error::Saved(s);
        if bytes.len() < HEADER {
            return Err(saved(Saved::Length));
        }
        if &bytes[..4] != MAGIC {
            return Err(saved(Saved::Magic));
        }
        if bytes[4] != VERSION {
            return Err(saved(Saved::Version));
        }
        let word = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        if Trial::saved_library(bytes) != Some(catalog.library()) {
            return Err(saved(Saved::Library));
        }
        let count = usize::from(word(12));
        if bytes.len() != Trial::saved_size(count) {
            return Err(saved(Saved::Length));
        }
        if sum(&bytes[..14]).wrapping_add(sum(&bytes[HEADER..])) != word(14) {
            return Err(saved(Saved::Sum));
        }
        let theorem = catalog
            .assertion(usize::from(word(9)))
            .filter(|&t| catalog.db.stmt(t).kind == Kind::Theorem)
            .ok_or(saved(Saved::Theorem))?;
        let mut trial = Trial::start(catalog.clone(), theorem)?;
        trial.finish_on = finish;
        let mut steps = Vec::with_capacity(count);
        for (i, raw) in bytes[HEADER..].as_chunks::<STEP>().0.iter().enumerate() {
            let first = raw[0] & FIRST != 0;
            if i == 0 && !first {
                return Err(saved(Saved::GroupMark));
            }
            let goal = GoalId::from(raw[0] & !FIRST);
            let word = u16::from_le_bytes([raw[1], raw[2]]);
            let number = usize::from(word & NUMBER);
            let act = match word >> 14 {
                0 => catalog.assertion(number).map(Act::Apply),
                1 => trial.session.hyps.get(number).map(|h| Act::Close(h.0)),
                _ => return Err(saved(Saved::Tag(i))),
            };
            let act = act.ok_or_else(|| {
                let why = match word >> 14 {
                    0 => Error::NotAnAssertion,
                    _ => Error::NotAHypothesis,
                };
                saved(Saved::Replay(i, Box::new(why)))
            })?;
            steps.push(Logged {
                step: Step { goal, act },
                first,
            });
        }
        trial
            .replay(&steps)
            .map_err(|(i, e)| saved(Saved::Replay(i, Box::new(e))))?;
        let screen = bytes[11];
        Ok((trial, (screen != NO_GOAL).then_some(GoalId::from(screen))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(len: usize, count: u16) -> Vec<u8> {
        let mut out = vec![0xa5; len];
        if len >= HEADER {
            out[12..14].copy_from_slice(&count.to_le_bytes());
        }
        out
    }

    #[test]
    fn the_calculator_makes_the_appvar_at_304_bytes() {
        assert_eq!(MAKES, 304);
    }

    #[test]
    fn the_header_count_and_the_size_it_needs() {
        assert_eq!(Trial::saved_count(&bytes(16, 7)), Some(7));
        assert_eq!(Trial::saved_count(&bytes(15, 7)), None);
        assert_eq!(Trial::saved_size(0), 16);
        assert_eq!(Trial::saved_size(3), 25);
        assert_eq!(Trial::saved_room(), 304);
    }

    #[test]
    fn bytes_past_the_counted_steps_up_to_304_are_cut_off() {
        for len in [26, 27, 100, 303, 304] {
            let saved = bytes(len, 3);
            assert_eq!(Trial::saved_steps(&saved), &saved[..25], "{len}");
        }
        let empty = bytes(304, 0);
        assert_eq!(Trial::saved_steps(&empty), &empty[..16]);
        let most = bytes(304, 95);
        assert_eq!(Trial::saved_steps(&most), &most[..301]);
    }

    #[test]
    fn every_other_length_comes_back_as_it_is() {
        let cases = [
            (0, 0),
            (15, 0),
            (16, 0),
            (16, 1),
            (24, 3),
            (25, 3),
            (305, 3),
            (400, 0),
            (304, 96),
            (304, 97),
            (304, 0x0100),
            (303, 96),
            (304, 0xffff),
        ];
        for (len, count) in cases {
            let saved = bytes(len, count);
            assert_eq!(
                Trial::saved_steps(&saved),
                &saved[..],
                "{len} bytes, {count} steps"
            );
        }
    }
}
