use mcpack::mm::{Database, Kind, Parsed, StmtId, Tree};

/// Goals the calculator's table holds.
pub const MAX_GOALS: usize = 96;
/// Unknowns a proof may make.
pub const MAX_UNKNOWNS: usize = 255;
/// Bytes of term heap.
pub const MAX_HEAP: usize = 1400;
/// Stored distinct variable conditions.
pub const MAX_CONDITIONS: usize = 192;
/// Variables the finish may try across all its unknowns in one step.
pub const MAX_ASSIGNS: usize = 400;

/// The limit a step would pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    Goals,
    Unknowns,
    Heap,
    Conditions,
}

/// What a session has made, in the units the calculator holds it in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Every goal made, open or closed.
    pub goals: usize,
    /// Every unknown made, bound or not.
    pub unknowns: usize,
    /// Bytes of term heap: a syntax node or a variable of the theorem one byte, an unknown leaf
    /// two.
    pub heap: usize,
    /// Distinct variable conditions stored, a pair of an applied assertion for each.
    pub conditions: usize,
}

impl Counts {
    /// What the theorem itself starts with: its goal and each essential hypothesis, a byte a node.
    pub(super) fn start(parsed: &Parsed) -> Counts {
        Counts {
            goals: 1,
            unknowns: 0,
            heap: nodes(&parsed.conclusion) + parsed.hyps.iter().map(|t| nodes(t)).sum::<usize>(),
            conditions: 0,
        }
    }

    /// What applying an assertion adds: a goal per essential hypothesis, an unknown per
    /// mandatory variable, and its conclusion and hypotheses with every variable an unknown leaf.
    /// This is the one place that decides what is counted.
    pub(super) fn apply(db: &Database, assertion: StmtId, parsed: &Parsed) -> Counts {
        let floats = db
            .stmt(assertion)
            .frame
            .hyps
            .iter()
            .filter(|&&h| db.stmt(h).kind == Kind::Float)
            .count();
        let leaves = |tree: &Tree| with_unknowns(db, tree);
        let frame = &db.stmt(assertion).frame;
        let mandatory = |v| {
            frame
                .hyps
                .iter()
                .any(|&h| db.stmt(h).kind == Kind::Float && db.stmt(h).expr[1] == v)
        };
        Counts {
            conditions: frame
                .dv
                .iter()
                .filter(|&&(x, y)| mandatory(x) && mandatory(y))
                .count(),
            goals: parsed.hyps.len(),
            unknowns: floats,
            heap: leaves(&parsed.conclusion) + parsed.hyps.iter().map(|t| leaves(t)).sum::<usize>(),
        }
    }

    /// The counts after adding `cost`, or the first limit that would pass.
    pub(super) fn charge(self, cost: Counts) -> Result<Counts, Cap> {
        let next = Counts {
            goals: self.goals + cost.goals,
            unknowns: self.unknowns + cost.unknowns,
            heap: self.heap + cost.heap,
            conditions: self.conditions + cost.conditions,
        };
        if next.goals > MAX_GOALS {
            Err(Cap::Goals)
        } else if next.unknowns > MAX_UNKNOWNS {
            Err(Cap::Unknowns)
        } else if next.heap > MAX_HEAP {
            Err(Cap::Heap)
        } else if next.conditions > MAX_CONDITIONS {
            Err(Cap::Conditions)
        } else {
            Ok(next)
        }
    }
}

fn nodes(tree: &Tree) -> usize {
    1 + tree.children.iter().map(|c| nodes(c)).sum::<usize>()
}

/// The bytes of `tree` with every variable an unknown leaf of two.
fn with_unknowns(db: &Database, tree: &Tree) -> usize {
    if db.stmt(tree.stmt).kind == Kind::Float {
        return 2;
    }
    1 + tree
        .children
        .iter()
        .map(|c| with_unknowns(db, c))
        .sum::<usize>()
}
