//! The fixtures of the finish's boundaries: sources small enough to say what the finish must do,
//! and the helpers that run them on both sides.

use crate::finish_case::{Case, ended};
use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::rig::*;
use crate::support::*;
use mcedit::{Act, Catalog, Trial};
use mcpack::mm::{Database, Grammar};

/// A source parsed, packed and mirrored for the rest of the run.
pub struct Fx {
    pub db: &'static Database,
    pub bytes: Vec<u8>,
    pub mirror: Mirror<'static>,
}

pub fn fx(src: &str) -> Fx {
    let db: &'static Database = Box::leak(Box::new(parse(src)));
    let bytes = pack_all(db);
    let grammar: &'static Grammar<'static> =
        Box::leak(Box::new(Grammar::new(db, &[("|-", "wff")]).unwrap()));
    let catalog = Catalog::new(db, grammar, crc(&bytes));
    let mirror = Mirror::new(db, catalog, &bytes);
    Fx { db, bytes, mirror }
}

impl Fx {
    pub fn eg(&self, base: u16) -> Eg {
        Eg::new(&self.bytes, base)
    }

    /// `theorem` started on `eg` and the steps taken on both sides, every table compared after
    /// each, the model's finish off.
    pub fn both(&self, eg: Eg, theorem: &str, steps: &[(u32, &str)]) -> Both<'static, '_> {
        let mut both = Both::start_in(eg, &self.mirror, theorem).unwrap();
        both.thorough = false;
        for &(goal, label) in steps {
            both.taken(goal, self.act(label), &format!("{theorem} {label}"));
        }
        both
    }

    /// The step a label names: an assertion to apply, or with a leading `!` a hypothesis to close with.
    pub fn act(&self, label: &str) -> Act {
        match label.strip_prefix('!') {
            Some(hyp) => Act::Close(self.db.find(hyp).unwrap()),
            None => Act::Apply(self.db.find(label).unwrap()),
        }
    }

    /// The steps taken and the end state saved, with a mark left in EG_DONE past every condition
    /// that no check may disturb.
    pub fn ended(&self, eg: Eg, theorem: &str, steps: &[(u32, &str)]) -> Case<'static> {
        let mut both = self.both(eg, theorem, steps);
        seed_done(&mut both.eg);
        ended(both).unwrap_or_else(|_| panic!("{theorem}: a goal is left open"))
    }
}

impl Fx {
    /// `theorem` started and its steps taken on a machine whose workspace is at `base`, nothing
    /// else on the way compared, and the model's finish run from the saved log.
    pub fn placed(&self, base: u16, theorem: &str, steps: &[(u32, &str)]) -> Case<'static> {
        let mut eg = self.eg(base);
        eg.term_at = if base < 0x9000 { 0xE000 } else { 0x9000 };
        let number = |label: &str| self.mirror.number(label) as u16;
        let regs = eg.regs(0xA5, number(theorem));
        assert_eq!(
            eg.call("EG_START", regs).status(),
            OK,
            "{theorem} starts at {base:04X}"
        );
        let catalog = &self.mirror.catalog;
        let mut trial = Trial::start(catalog.clone(), self.db.find(theorem).unwrap()).unwrap();
        trial.set_finish(false);
        for &(goal, label) in steps {
            let step = eg.apply(goal as u8, usize::from(number(label)));
            assert_eq!(step.status(), OK, "{theorem} {label} at {base:04X}");
            trial.apply(goal, self.db.find(label).unwrap()).unwrap();
        }
        seed_done(&mut eg);
        Case::new(
            eg,
            format!("{theorem} at {base:04X}"),
            catalog,
            &trial.save(None),
        )
    }
}

/// The compare of the visit count with its cap, which eg_visit and ew_visit make against the high
/// byte of EG_MAX_VISITS, written as `high` in the image: the cap is `high` times 256 visits.
pub fn patch_visit_cap(eg: &mut Eg, high: u8) {
    let find = |load: u8, other: u8| -> Vec<usize> {
        // ld a,h / cp high / jr c / jr nz / ld a,l / or a / jr nz
        EG.code
            .windows(11)
            .enumerate()
            .filter(|(_, w)| {
                w[0] == load
                    && w[1] == 0xFE
                    && w[2] == 0x08
                    && w[3] == 0x38
                    && w[5] == 0x20
                    && w[7] == other
                    && w[8] == 0xB7
                    && w[9] == 0x20
            })
            .map(|(at, _)| at)
            .collect()
    };
    let mut hits = find(0x7C, 0x7D);
    hits.extend(find(0x7A, 0x7B));
    assert_eq!(hits.len(), 2, "eg_visit and ew_visit make the compare");
    for at in hits {
        let addr = usize::from(EG.org) + at + 2;
        if addr < 0x4000 {
            eg.rig.m.load_flash(0, addr, &[high]);
        } else {
            eg.rig
                .m
                .load_flash(mcemu::FLASH_TEST_PAGE, addr - 0x4000, &[high]);
        }
    }
}

/// The last bit of EG_DONE, a condition the fixtures never reach: a finish that empties EG_DONE
/// clears it and one that restores EG_DONE keeps it.
pub fn seed_done(eg: &mut Eg) {
    let last = k("EG_DONE") + k("EG_DONE_SIZE") - 1;
    eg.rig.poke(eg.base + last as u16, &[0x80]);
}

/// eg_finish started with `budget` and called again until it answers anything but EG_MORE: that
/// answer and the calls made.
pub fn finish_end(eg: &mut Eg, budget: u16) -> (Out, usize) {
    finish_from(eg, 1, budget)
}

/// The same with `first` in A at the first call.
pub fn finish_from(eg: &mut Eg, first: u8, budget: u16) -> (Out, usize) {
    for call in 0..100_000 {
        let mut regs = eg.regs(if call == 0 { first } else { 0 }, 0x5A5A);
        regs.bc = budget;
        regs.de = 0x5A5A;
        let out = eg.call("EG_FINISH", regs);
        if out.status() != MORE {
            return (out, call + 1);
        }
    }
    panic!("a finish that does not end");
}

/// The engine's cap of assigns, `ld de,400` before the compare in eg_finish, written as `cap` in the image.
pub fn patch_cap(eg: &mut Eg, cap: u16) {
    let at = [0x11, 0x90, 0x01, 0xB7, 0xED, 0x52, 0x3E, SEARCH];
    let hits: Vec<usize> = EG
        .code
        .windows(at.len())
        .enumerate()
        .filter(|w| w.1 == at)
        .map(|w| w.0)
        .collect();
    assert_eq!(hits.len(), 1, "the compare with the cap is found once");
    let addr = usize::from(EG.org) + hits[0] + 1;
    let bytes = cap.to_le_bytes();
    if addr < 0x4000 {
        eg.rig.m.load_flash(0, addr, &bytes);
    } else {
        eg.rig
            .m
            .load_flash(mcemu::FLASH_TEST_PAGE, addr - 0x4000, &bytes);
    }
}

/// A fixture: `extra` more variables of wff, an assertion `ax` whose one hypothesis joins two
/// variables by a distinct pair, `axv` that closes it leaving two unknowns, and the theorems
/// `t` (whose proof names the two as dummies, so the pair is in its second list), `tn` (which
/// has no pair of its own) and `to` (which `cut` and `axv` finish at the first choice).
pub fn src(extra: usize) -> String {
    let more: String = (0..extra).map(|i| format!(" v{i}")).collect();
    let floats: String = (0..extra)
        .map(|i| format!("wv{i} $f wff v{i} $.\n"))
        .collect();
    format!(
        "
$c ( ) -> wff |- $.
$v ph ps ch th{more} $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wth $f wff th $.
{floats}wi $a wff ( ph -> ps ) $.
axv $a |- ( ph -> ps ) $.
${{
  $d ps ch $.
  ax.1 $e |- ( ps -> ch ) $.
  ax $a |- ( ph -> ph ) $.
$}}
${{
  $d ps ch $.
  t $p |- ( ph -> ph ) $= wph wps wch wps wch axv ax $.
$}}
tn $p |- ( ph -> ph ) $= wph wps wch wps wch axv ax $.
${{
  cut.1 $e |- ( ph -> ps ) $.
  cut $a |- ( ph -> ch ) $.
$}}
to $p |- ( th -> th ) $= wth wth wth wth wth axv cut $.
"
    )
}
