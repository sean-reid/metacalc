//! The calls of a proof view through the app's far entries, in the order fm's header gives, and
//! what they leave in fm's memory, read from the spare page by the build's labels.

use crate::app::*;
use crate::pw_rom::{BLOCK_AT, FIND_BLOCK, MARK, call};
use crate::support::SPARE_PAGE;

pub const NOT_OPEN: u8 = 1;
pub const NO_TABLE: u8 = 48;
pub const SYNTAX: u8 = 42;
pub const MORE: u8 = 45;
pub const LIMIT: u8 = 10;

/// T-states of each call of a view, by entry.
#[derive(Default, Clone, Copy)]
pub struct Spent {
    pub walk: u64,
    pub find: u64,
    pub drop: u64,
    pub goals: u64,
    pub puts: u64,
    pub nodes: u64,
    pub trims: u64,
    pub fit: u64,
    pub draw: u64,
}

impl Spent {
    pub fn all(&self) -> u64 {
        self.walk
            + self.find
            + self.drop
            + self.goals
            + self.puts
            + self.nodes
            + self.trims
            + self.fit
            + self.draw
    }
}

pub fn spare(app: &mut App, label: &str, len: usize) -> Vec<u8> {
    let at = usize::from(app.label(label) - 0xC000);
    app.m.ram_page(SPARE_PAGE)[at..at + len].to_vec()
}

pub fn spare_at(app: &mut App, address: u16, len: usize) -> Vec<u8> {
    let at = usize::from(address - 0xC000);
    app.m.ram_page(SPARE_PAGE)[at..at + len].to_vec()
}

pub fn word(app: &mut App, label: &str) -> u16 {
    let b = spare(app, label, 2);
    u16::from_le_bytes([b[0], b[1]])
}

pub fn is(app: &mut App, name: &str, label: &str) -> bool {
    let want = app.label(label);
    word(app, name) == want
}

pub fn far(app: &mut App, name: &str, input: In) -> Done {
    call(app, name, input)
}

pub fn open(app: &mut App) -> Done {
    let done = far(app, "far_fm_open", In::default());
    assert_eq!(done.status(), 0);
    assert!(is(app, "kv_ready", "FM_OWNED"));
    done
}

pub fn shape(app: &mut App, tc: u8, n: usize) -> Done {
    app.poke(BLOCK_AT, &[MARK; 8]);
    let input = In {
        a: tc,
        de: BLOCK_AT,
        hl: n as u16,
        f: 0xFF,
        ..In::default()
    };
    far(app, "far_pw_shape", input)
}

pub fn find(app: &mut App) -> Done {
    app.poke(BLOCK_AT, &[MARK; FIND_BLOCK]);
    let input = In {
        hl: 1,
        de: BLOCK_AT,
        f: 0xFF,
        ..In::default()
    };
    far(app, "far_pw_find", input)
}

pub fn drop_walk(app: &mut App) -> Done {
    far(app, "far_fm_drop", In::default())
}

/// A goal built into FM_SCRATCH, where fm_put reads the tokens.
pub fn goal(app: &mut App, g: usize, budget: u16) -> Done {
    let buffer = app.label("FM_SCRATCH");
    app.poke(buffer, &[MARK; 255]);
    let input = In {
        a: g as u8,
        bc: budget,
        de: buffer,
        f: 0xFF,
        ..In::default()
    };
    far(app, "far_pw_goal", input)
}

pub fn goal_more(app: &mut App) -> u8 {
    let input = In {
        bc: 0,
        de: app.label("FM_SCRATCH"),
        f: 0xFF,
        ..In::default()
    };
    far(app, "far_pw_goal_more", input).status()
}

pub fn put(app: &mut App, built: &Done) -> Done {
    let input = In {
        bc: built.regs.bc & 0xFF00,
        hl: built.regs.hl,
        ..In::default()
    };
    far(app, "far_fm_put", input)
}

pub fn select(app: &mut App, k: u8) -> Done {
    let input = In {
        de: u16::from(k),
        ..In::default()
    };
    far(app, "far_fm_select", input)
}

pub fn nodes(app: &mut App) -> Done {
    far(app, "far_fm_nodes", In::default())
}

pub fn trim(app: &mut App, index: u8) -> Done {
    let input = In {
        de: u16::from(index),
        ..In::default()
    };
    far(app, "far_fm_trim", input)
}

pub fn fit_each(app: &mut App, rows: usize, hyp: usize, concl: usize) -> Done {
    let input = In {
        bc: (rows as u16) << 8,
        de: ((hyp as u16) << 8) | concl as u16,
        ..In::default()
    };
    far(app, "far_fm_fit_each", input)
}

/// The theorem's goal table as the walk leaves it: the goals' subgoal lists.
pub struct Table {
    pub goals: usize,
    pub starts: Vec<usize>,
    pub links: Vec<u8>,
}

impl Table {
    pub fn read(app: &mut App) -> Table {
        let goals = usize::from(spare(app, "pv_goals", 1)[0]);
        let count = usize::from(word(app, "pv_links"));
        let starts: Vec<usize> = spare(app, "pw_lstart", 2 * goals)
            .chunks(2)
            .map(|c| usize::from(c[0]) | usize::from(c[1]) << 8)
            .collect();
        Table {
            goals,
            starts,
            links: spare(app, "pw_links", count),
        }
    }

    /// The goals a goal takes as its subgoals, in order.
    pub fn subgoals(&self, g: usize) -> &[u8] {
        let end = self.starts.get(g + 1).copied().unwrap_or(self.links.len());
        &self.links[self.starts[g]..end]
    }

    pub fn root(&self) -> usize {
        self.goals - 1
    }
}

/// What fm holds of statement `i` of the store, tables built in order: its symbol ids, and its
/// nodes as (first token, last token, depth).
pub struct Held {
    pub ids: Vec<u8>,
    pub nodes: Vec<(usize, usize, usize)>,
}

pub fn held(app: &mut App, i: usize) -> Held {
    let hdr = app.label("FM_HDR") + 8 * i as u16;
    let h = spare_at(app, hdr, 8);
    let tokp = u16::from_le_bytes([h[0], h[1]]);
    let tokens = usize::from(h[2]);
    let records = spare_at(app, tokp, 4 * tokens);
    let count = usize::from(h[3]);
    let base = usize::from(u16::from_le_bytes([h[4], h[5]]));
    let plane = |app: &mut App, name: &str| spare(app, name, base + count)[base..].to_vec();
    let (first, last, depth) = (
        plane(app, "FM_FIRST"),
        plane(app, "FM_LAST"),
        plane(app, "FM_DEPTH"),
    );
    Held {
        ids: records.chunks(4).map(|r| r[0]).collect(),
        nodes: (0..count)
            .map(|k| (first[k].into(), last[k].into(), depth[k].into()))
            .collect(),
    }
}
