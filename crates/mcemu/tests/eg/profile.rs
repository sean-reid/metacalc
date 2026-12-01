use crate::library::{PROFILE_AT, shipped, sweep};
use crate::mirror::Mirror;
use crate::rig::*;
use crate::support::*;
use mcedit::Catalog;
use mcemu::Stop;
use mcpack::mm::{self, Grammar};
use std::collections::BTreeMap;

/// T-states charged to a routine: its own, and with everything it called.
#[derive(Debug, Default, Clone, Copy)]
pub struct Row {
    pub calls: u64,
    pub exclusive: u64,
    pub inclusive: u64,
}

/// Where the T-states of one call of the engine went, by routine. A routine is whatever a taken
/// call reached; the reader's `lib_` entries are one line each with everything under them.
#[derive(Debug, Default)]
pub struct Profile {
    pub title: String,
    pub total: u64,
    pub rows: BTreeMap<String, Row>,
}

impl Profile {
    pub fn new(title: &str) -> Profile {
        Profile {
            title: title.to_string(),
            ..Profile::default()
        }
    }

    pub fn table(&self, rows: usize) -> String {
        let mut by_inclusive: Vec<_> = self.rows.iter().collect();
        by_inclusive.sort_by_key(|(_, r)| std::cmp::Reverse(r.inclusive));
        let mut out = format!("{}: {} T-states\n", self.title, self.total);
        out += "  routine                 calls   exclusive  excl %   inclusive  incl %\n";
        let pct = |n: u64| 100.0 * n as f64 / self.total as f64;
        for (name, r) in by_inclusive.iter().take(rows) {
            out += &format!(
                "  {name:<22} {:>6} {:>11} {:>6.1}% {:>11} {:>6.1}%\n",
                r.calls,
                r.exclusive,
                pct(r.exclusive),
                r.inclusive,
                pct(r.inclusive)
            );
        }
        let mut by_exclusive: Vec<_> = self.rows.iter().collect();
        by_exclusive.sort_by_key(|(_, r)| std::cmp::Reverse(r.exclusive));
        out += "  by exclusive:";
        for (name, r) in by_exclusive.iter().take(8) {
            out += &format!(" {name} {:.1}%,", pct(r.exclusive));
        }
        out.pop();
        out + "\n"
    }
}

/// The labels of an image that lie in its code, sorted by address.
struct Symbols {
    at: Vec<(u16, String)>,
}

impl Symbols {
    fn of(image: Image) -> Symbols {
        let end = image.org as usize + image.code.len();
        let mut at: Vec<(u16, String)> = image
            .labels
            .lines()
            .filter_map(|line| {
                let (name, value) = line.split_once(" = ")?;
                let addr = u32::from_str_radix(value.strip_prefix('$')?, 16).ok()?;
                let in_code = addr >= u32::from(image.org) && (addr as usize) < end;
                (in_code && !name.starts_with("__")).then(|| (addr as u16, name.to_lowercase()))
            })
            .collect();
        at.sort_by_key(|(a, n)| {
            (
                *a,
                !(n.starts_with("eg_") || n.starts_with("lib_")),
                n.clone(),
            )
        });
        Symbols { at }
    }

    fn name(&self, addr: u16) -> String {
        let i = self.at.partition_point(|(a, _)| *a <= addr);
        let first = self.at[..i].last().map_or(addr, |l| l.0);
        let at = self.at.partition_point(|(a, _)| *a < first);
        self.at[at].1.clone()
    }
}

impl Eg {
    /// One call of `entry` executed an instruction at a time, its T-states charged to routines
    /// by the calls and returns seen. The machine ends as an unprofiled call leaves it, which the
    /// call checks against a run of its own from the same state.
    pub fn call_profiled(&mut self, entry: &str, regs: Regs, profile: &mut Profile) -> Out {
        let symbols = Symbols::of(self.rig.image);
        let snapshot = self.rig.m.snapshot();
        let plain = self.rig.call(entry, regs);
        let want = self.workspace();
        self.rig.m.restore(&snapshot);

        let image = self.rig.image;
        let driver = self.rig.label("CALL_ENTRY");
        let target = self.rig.label(entry);
        self.rig.prepare(entry, regs);
        let mut frames: Vec<(String, u16)> = Vec::new();
        let mut rooted = false;
        let (mut pc, mut sp) = (driver, self.rig.sp);
        let mut first = true;
        let mut total = 0u64;
        let byte = |rig: &mut Rig, addr: u16| -> u8 {
            let off = usize::from(addr).wrapping_sub(usize::from(image.org));
            if addr < 0x8000 {
                image.code.get(off).copied().unwrap_or(0)
            } else {
                rig.peek(addr, 1)[0]
            }
        };
        loop {
            if !rooted && pc == target {
                rooted = true;
                frames.push((entry.to_lowercase(), sp));
                profile.rows.entry(entry.to_lowercase()).or_default().calls += 1;
            }
            let run = if first {
                self.rig.m.run(pc, 1)
            } else {
                self.rig.m.resume(1)
            };
            first = false;
            let ts = u64::from(run.tstates);
            total += ts;
            let after = self.rig.m.regs();
            let top = frames
                .last()
                .map_or("(driver)", |f| f.0.as_str())
                .to_string();
            profile.rows.entry(top.clone()).or_default().exclusive += ts;
            let mut seen: Vec<&str> = Vec::new();
            for (name, _) in &frames {
                if !seen.contains(&name.as_str()) {
                    seen.push(name);
                    profile.rows.get_mut(name).unwrap().inclusive += ts;
                }
            }
            if frames.is_empty() {
                profile.rows.entry(top).or_default().inclusive += ts;
            }
            let op = byte(&mut self.rig, pc);
            let call = op == 0xCD || op & 0xC7 == 0xC4;
            let leaf = frames.last().is_some_and(|f| f.0.starts_with("lib_"));
            if rooted && call && !leaf && after.pc != pc.wrapping_add(3) {
                let name = symbols.name(after.pc);
                profile.rows.entry(name.clone()).or_default().calls += 1;
                frames.push((name, after.sp));
            }
            while frames.last().is_some_and(|f| after.sp > f.1) {
                frames.pop();
            }
            if run.stop == Stop::Halted {
                break;
            }
            assert_eq!(run.stop, Stop::Limit, "{entry} stopped early");
            (pc, sp) = (after.pc, after.sp);
        }
        let _ = sp;
        profile.total += total;
        assert_eq!(
            total,
            u64::from(plain.tstates),
            "{entry}: stepped and whole runs differ"
        );
        let out = self.rig.outcome(plain.tstates);
        assert!(
            self.workspace() == want,
            "{entry}: the stepped run left another workspace"
        );
        out
    }
}

fn index_of(db: &mm::Database, label: &str) -> usize {
    db.theorems()
        .position(|t| db.stmt(t).label == label)
        .unwrap()
}

/// The entry of `costs` at the median.
fn median<T: Clone>(costs: &[(u32, String, T)]) -> (String, T) {
    let mut sorted: Vec<_> = costs.iter().collect();
    sorted.sort_by_key(|c| c.0);
    let at = sorted[sorted.len() / 2];
    (at.1.clone(), at.2.clone())
}

/// Where the T-states of a step go over ring: the median apply of the sweep, rglcom4d's step 47
/// and grpinva's step 50, and the median start. Each is stepped an instruction at a time.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn where_the_time_goes() {
    let (src, bytes) = shipped("ring");
    let db = mm::parse(src.into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&bytes));
    let mirror = Mirror::new(&db, catalog, &bytes);
    let all = sweep("ring", WS_ABOVE, 0..usize::MAX, 1, true);
    let (label, step) = median(&all.apply_costs);
    println!("the median apply is {label} step {step}");
    let starts: Vec<(u32, String, ())> = all
        .start_costs
        .iter()
        .map(|c| (c.0, c.1.clone(), ()))
        .collect();
    let (start, _) = median(&starts);
    println!("the median start is {start}");
    let worst = |costs: &[(u32, String, usize)]| {
        let w = costs.iter().max_by_key(|c| c.0).unwrap();
        (w.1.clone(), w.2)
    };
    let mut tables = Vec::new();
    for (label, step) in [
        (label, step),
        ("rglcom4d".to_string(), 47),
        ("grpinva".to_string(), 50),
        worst(&all.apply_costs),
        worst(&all.close_costs),
    ] {
        PROFILE_AT.with(|at| *at.borrow_mut() = vec![(label.clone(), step)]);
        let i = index_of(&db, &label);
        let t = sweep("ring", WS_ABOVE, i..i + 1, 1, true);
        assert_eq!(t.profiles.len(), 1, "{label} step {step} was profiled");
        tables.push(t.profiles[0].table(26));
    }
    PROFILE_AT.with(|at| at.borrow_mut().clear());
    let mut eg = Eg::new(&bytes, WS_ABOVE);
    eg.watch = false;
    eg.profile = Some(Profile::new(&format!("start {start}")));
    let regs = eg.regs(0xA5, mirror.number(&start) as u16);
    assert_eq!(eg.call("EG_START", regs).status(), OK);
    tables.push(eg.profiled[0].table(26));
    println!("{}", tables.join("\n"));
}
