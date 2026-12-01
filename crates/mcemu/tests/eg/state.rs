use crate::rig::*;

/// The engine's workspace read back, with the tables cut at their tops.
pub struct State {
    pub ws: Vec<u8>,
    pub arity: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Goal {
    pub term: usize,
    pub state: u8,
    pub children: usize,
    pub number: u16,
    pub first_unknown: u8,
    pub first_child: u8,
}

impl State {
    pub fn read(eg: &mut Eg) -> State {
        let ws = eg.workspace();
        let arity = ws[k("EG_ARITY")..k("EG_ARITY") + k("EG_ARITY_SIZE")].to_vec();
        State { ws, arity }
    }

    /// The session's bytes up to the tops of its tables, which is what a run must reproduce
    /// whichever way it got there.
    pub fn session(&self) -> Vec<u8> {
        let at = |name: &str, len: usize| self.ws[k(name)..k(name) + len].to_vec();
        let mut v = self.ws[..k("V_VISITS")].to_vec();
        v.push(self.ws[k("V_STATE")]);
        v.push(self.ws[k("V_SNAP")]);
        v.push(self.ws[k("V_PROV")]);
        v.extend(at("EG_GOALS", 7 * self.goals()));
        v.extend(at("EG_UNK", 3 * self.unknowns()));
        v.extend(at("EG_HEAP", self.heap_used()));
        v.extend(at("EG_COND", 2 * self.conds()));
        v.extend(at("EG_ARITY", self.byte("V_NSYN")));
        v.extend(at("EG_HYPS", 2 * self.byte("V_NHYP")));
        v.extend(at("EG_PAIRS", 2 * self.byte("V_NPAIR")));
        v.extend(at("EG_DONE", k("EG_DONE_SIZE")));
        v
    }

    /// The three tables no step changes and eg_save leaves out, whole.
    pub fn constants(&self) -> Vec<u8> {
        self.ws[k("EG_ARITY")..k("EG_PERSIST_SIZE")].to_vec()
    }

    /// The bytes eg_save copies.
    pub fn copied(&self) -> Vec<u8> {
        self.ws[..k("EG_SNAP_SIZE")].to_vec()
    }

    /// The copy region.
    pub fn snap(&self) -> Vec<u8> {
        self.ws[k("EG_SNAP")..k("EG_SNAP") + k("EG_SNAP_SIZE")].to_vec()
    }

    pub fn byte(&self, name: &str) -> usize {
        usize::from(self.ws[k(name)])
    }

    pub fn word_at(&self, at: usize) -> usize {
        usize::from(u16::from_le_bytes([self.ws[at], self.ws[at + 1]]))
    }

    pub fn goals(&self) -> usize {
        self.byte("V_NGOAL")
    }

    pub fn unknowns(&self) -> usize {
        self.byte("V_NUNK")
    }

    pub fn conds(&self) -> usize {
        self.byte("V_NCOND")
    }

    pub fn heap_used(&self) -> usize {
        self.word_at(k("V_HEAP")) - k("EG_HEAP")
    }

    pub fn goal(&self, g: usize) -> Goal {
        let at = k("EG_GOALS") + 7 * g;
        let e = &self.ws[at..at + 7];
        Goal {
            term: usize::from(u16::from_le_bytes([e[0], e[1]])),
            state: e[2] & 3,
            children: usize::from(e[2] >> 2),
            number: u16::from_le_bytes([e[3], e[4]]),
            first_unknown: e[5],
            first_child: e[6],
        }
    }

    /// The binding of unknown `id` as an offset, 0 when unbound, and the variable it renames.
    pub fn unknown(&self, id: usize) -> (usize, u8) {
        let at = k("EG_UNK") + 3 * id;
        (self.word_at(at), self.ws[at + 2])
    }

    /// Whether the check has found condition `i` ground and held.
    pub fn condition_done(&self, i: usize) -> bool {
        self.ws[k("EG_DONE") + i / 8] >> (i % 8) & 1 == 1
    }

    pub fn condition(&self, i: usize) -> (u8, u8) {
        let at = k("EG_COND") + 2 * i;
        (self.ws[at], self.ws[at + 1])
    }

    /// The term at `off` with every bound unknown followed, the form the model's mirror gives;
    /// returns the offset after the term as stored.
    pub fn resolve(&self, off: usize, out: &mut Vec<u8>) -> usize {
        let b = self.ws[off];
        if b == 0xFF {
            let id = usize::from(self.ws[off + 1]);
            match self.unknown(id).0 {
                0 => out.extend([0xFF, id as u8]),
                bound => {
                    self.resolve(bound, out);
                }
            }
            off + 2
        } else if b >= 0x80 {
            out.push(b);
            off + 1
        } else {
            out.push(b);
            let mut next = off + 1;
            for _ in 0..self.arity[usize::from(b)] {
                next = self.resolve(next, out);
            }
            next
        }
    }
}
