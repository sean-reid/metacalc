//! A probe, not a test of the app: one call traced an instruction at a time and split by routine, on
//! the reference OS.

use crate::app::*;
use crate::realos::BASE;
use mcemu::Regs;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

const RAM_START: usize = 0x20_0000;
const PAGE_RAM: u8 = 5;
const PAGE_OS: u8 = 6;

#[derive(Clone, Copy)]
pub struct Step {
    pub page: u8,
    pub pc: u16,
    pub sp: u16,
    pub op: [u8; 2],
    pub t: u32,
}

pub struct Trace {
    pub steps: Vec<Step>,
    pub status: u8,
}

/// Calls `target` on the entry page with interrupts off and records every instruction up to the
/// driver's jump to `screen_ret`.
pub fn trace(app: &mut App, target: u16, input: In) -> Trace {
    let stop = app.label("screen_ret");
    let [lo, hi] = target.to_le_bytes();
    let [slo, shi] = stop.to_le_bytes();
    app.m.load_ram(app.driver, &[0xCD, lo, hi, 0xC3, slo, shi]);
    app.m.out_port(0x06, BASE);
    app.m.set_regs(&Regs {
        af: u16::from(input.a) << 8 | u16::from(input.f),
        bc: input.bc,
        de: input.de,
        hl: input.hl,
        ix: 0x1111,
        iy: 0x89F0,
        sp: app.stack,
        pc: app.driver,
        af2: 0x2222,
        bc2: 0x3333,
        de2: 0x4444,
        hl2: 0x5555,
        i: 0xFF,
        iff1: 0,
        iff2: 0,
        im: 1,
    });
    let mut steps = Vec::new();
    for _ in 0..20_000_000 {
        let regs = app.m.regs();
        let phys = app.m.physical_pc();
        let page = if phys >= RAM_START {
            PAGE_RAM
        } else {
            let p = (phys / 0x4000) as u8;
            if p <= BASE && BASE - p < 5 {
                BASE - p
            } else {
                PAGE_OS
            }
        };
        let op = app.m.read_ram(regs.pc, 2);
        steps.push(Step {
            page,
            pc: regs.pc,
            sp: regs.sp,
            op: [op[0], op[1]],
            t: app.m.clock(),
        });
        assert_ne!(regs.pc, 0x0038, "an interrupt was taken");
        if regs.pc == stop && page == 0 && steps.len() > 1 {
            let status = (regs.af >> 8) as u8;
            app.m.out_port(0x06, BASE);
            return Trace { steps, status };
        }
        app.m.resume(1);
    }
    panic!("the call to {target:04X} never returned");
}

/// The labels of each code page, by address.
pub struct Names {
    pages: [BTreeMap<u16, String>; 5],
}

fn labels_in(dir: &Path, into: &mut HashSet<String>) {
    labels_in_files(dir, "", into);
}

/// The labels of the files of `dir` whose names start with `prefix`.
fn labels_in_files(dir: &Path, prefix: &str, into: &mut HashSet<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().and_then(|f| f.to_str()).unwrap_or("");
        if !file.starts_with(prefix) {
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext != "inc" && ext != "z80" {
            continue;
        }
        for line in std::fs::read_to_string(&path).unwrap().lines() {
            if let Some((name, _)) = line.split_once(':') {
                let ok = !name.is_empty()
                    && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    && !name.starts_with(|c: char| c.is_ascii_digit());
                if ok {
                    into.insert(name.to_ascii_uppercase());
                }
            }
            for part in line.split("_ENTRY(").skip(1) {
                if let Some((args, _)) = part.split_once(')')
                    && let Some((_, stub)) = args.split_once(',')
                {
                    into.insert(stub.trim().to_ascii_uppercase());
                }
            }
        }
    }
}

impl Names {
    pub fn of(built: &Built) -> Names {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut sets: [HashSet<String>; 5] = Default::default();
        labels_in(&root.join("app/src"), &mut sets[0]);
        labels_in(&root.join("scr"), &mut sets[0]);
        labels_in(&root.join("ui"), &mut sets[1]);
        labels_in(&root.join("fm"), &mut sets[1]);
        labels_in(&root.join("lib"), &mut sets[2]);
        labels_in(&root.join("pw"), &mut sets[2]);
        labels_in(&root.join("kernel"), &mut sets[3]);
        labels_in(&root.join("eg"), &mut sets[3]);
        labels_in_files(&root.join("app/src"), "screen_try", &mut sets[4]);
        labels_in_files(&root.join("app/src"), "try_session", &mut sets[4]);
        labels_in_files(&root.join("app/src"), "far_eg", &mut sets[4]);
        labels_in_files(&root.join("app/src"), "eg_wrappers", &mut sets[3]);
        labels_in_files(&root.join("app/src"), "try_build", &mut sets[2]);
        let far: Vec<String> = [
            "FAR_JUMP",
            "FAR_PAGE0",
            "FAR_PAGE1",
            "FAR_PAGE2",
            "FAR_CROSS",
            "FAR_INIT",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let reader: Vec<String> = sets[0]
            .iter()
            .filter(|n| n.starts_with("FAR_LIB_"))
            .cloned()
            .collect();
        sets[1].extend(far.iter().cloned());
        sets[1].extend(reader);
        sets[2].extend(far.iter().cloned());
        sets[3].extend(far.iter().cloned());
        sets[4].extend(far);
        let mut pages: [BTreeMap<u16, String>; 5] = Default::default();
        for line in built.labels.lines() {
            let Some((key, value)) = line.split_once(" = ") else {
                continue;
            };
            let Ok(addr) = u16::from_str_radix(&value[1..], 16) else {
                continue;
            };
            if !(0x4000..0x8000).contains(&addr) {
                continue;
            }
            let key = key.trim().to_ascii_uppercase();
            for (p, set) in sets.iter().enumerate() {
                if set.contains(&key) {
                    let name = key.to_ascii_lowercase();
                    pages[p]
                        .entry(addr)
                        .and_modify(|old| {
                            if name.len() < old.len() {
                                *old = name.clone();
                            }
                        })
                        .or_insert(name);
                }
            }
        }
        Names { pages }
    }

    /// The label at `pc` of `page`, if one is exactly there.
    fn exact(&self, page: u8, pc: u16) -> Option<&str> {
        self.pages
            .get(usize::from(page))?
            .get(&pc)
            .map(String::as_str)
    }

    pub fn near(&self, page: u8, pc: u16) -> String {
        match page {
            PAGE_RAM => "ram".to_string(),
            PAGE_OS => "os".to_string(),
            p => match self.pages[usize::from(p)].range(..=pc).next_back() {
                Some((&at, name)) if at == pc => name.clone(),
                Some((&at, name)) => format!("{name}+{}", pc - at),
                None => format!("page{p}:{pc:04x}"),
            },
        }
    }
}

pub struct Node {
    pub name: String,
    pub depth: usize,
    pub start: u32,
    pub end: u32,
    pub own: u32,
    entry_sp: u16,
}

pub struct Profile {
    pub total: u32,
    /// By name: calls, inclusive T-states, the routine's own T-states.
    pub by_name: BTreeMap<String, (u32, u32, u32)>,
    pub far_calls: u32,
    pub far_own: u32,
}

fn is_call(op: u8) -> bool {
    op == 0xCD || (op & 0xC7) == 0xC4
}

fn is_rst(op: u8) -> bool {
    (op & 0xC7) == 0xC7
}

fn is_jump(op: [u8; 2]) -> bool {
    let o = op[0];
    o == 0xC3
        || (o & 0xC7) == 0xC2
        || o == 0x18
        || (o & 0xE7) == 0x20
        || o == 0x10
        || o == 0xE9
        || ((o == 0xDD || o == 0xFD) && op[1] == 0xE9)
        || o == 0xC9
        || (o & 0xC7) == 0xC0
}

pub fn profile(names: &Names, trace: &Trace) -> Profile {
    let steps = &trace.steps;
    let mut targets: HashSet<(u8, u16)> = HashSet::new();
    for w in steps.windows(2) {
        let (a, b) = (w[0], w[1]);
        if is_call(a.op[0]) && b.sp == a.sp.wrapping_sub(2) {
            targets.insert((b.page, b.pc));
        }
    }
    let mut nodes: Vec<Node> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut bases: Vec<usize> = Vec::new();
    let (mut far_calls, mut far_own) = (0, 0);
    let last = steps.last().unwrap().t;
    let close = |nodes: &mut Vec<Node>, i: usize, t: u32| nodes[i].end = t;
    for w in steps.windows(2) {
        let (a, b) = (w[0], w[1]);
        let dt = b.t.wrapping_sub(a.t);
        if let Some(&top) = stack.last() {
            nodes[top].own += dt;
            if nodes[top].name.starts_with("far_") {
                far_own += dt;
            }
        }
        let away = a.op[0] == 0x31 || a.op[0] == 0xF9;
        let back = a.op == [0xED, 0x7B];
        if away {
            bases.push(stack.len());
        } else if back {
            let base = bases.pop().expect("a stack to go back to");
            while stack.len() > base {
                let top = stack.pop().unwrap();
                close(&mut nodes, top, b.t);
            }
        } else {
            let base = bases.last().copied().unwrap_or(0);
            while stack.len() > base {
                let top = *stack.last().unwrap();
                if b.sp > nodes[top].entry_sp {
                    close(&mut nodes, top, b.t);
                    stack.pop();
                } else {
                    break;
                }
            }
        }
        let called = (is_call(a.op[0]) || is_rst(a.op[0])) && b.sp == a.sp.wrapping_sub(2);
        let through = names.exact(a.page, a.pc) == Some("far_jump");
        let tail = !called
            && is_jump(a.op)
            && (through
                || targets.contains(&(b.page, b.pc))
                || names
                    .exact(b.page, b.pc)
                    .is_some_and(|n| n.starts_with("far_") && !n.starts_with("far_page")))
            && stack
                .last()
                .is_none_or(|&top| nodes[top].name != names.near(b.page, b.pc));
        if called || tail {
            let name = names.near(b.page, b.pc);
            if name == "far_jump" {
                far_calls += 1;
            }
            nodes.push(Node {
                name,
                depth: stack.len(),
                start: b.t,
                end: last,
                own: 0,
                entry_sp: b.sp,
            });
            stack.push(nodes.len() - 1);
        }
    }
    let mut by_name: BTreeMap<String, (u32, u32, u32)> = BTreeMap::new();
    let mut open: Vec<&str> = Vec::new();
    for n in &nodes {
        open.truncate(n.depth);
        let e = by_name.entry(n.name.clone()).or_default();
        e.0 += 1;
        e.2 += n.own;
        if !open.contains(&n.name.as_str()) {
            e.1 += n.end.wrapping_sub(n.start);
        }
        open.push(&n.name);
    }
    Profile {
        total: last.wrapping_sub(steps[0].t),
        by_name,
        far_calls,
        far_own,
    }
}
