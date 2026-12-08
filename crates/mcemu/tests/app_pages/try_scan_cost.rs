//! What the candidate scan of the Try screen costs on the reference OS at 6 MHz, each window less the interrupt handlers
//! and the acceptance of each, so the same code gives the same figure. A landing is the blit that draws the goal the scan
//! is for; the windows run from the end of that blit (app_arm after it) to the end of the blit that first shows a candidate
//! row, to the end of the blit that takes the mark down, and one idle call from its entry to its return.

use crate::handled::{Handled, run_counting, step_counting_to};
use crate::list_rig::Lister;
use crate::theorem_rig::*;
use crate::try_exact::{Exact, Mark};
use crate::try_pending::*;
use crate::try_use::{appvar_in, ram_pages};
use mcui::Key;

/// The owner's budget from the landing to the first row: one second at 6 MHz.
pub const FIRST_ROW_BUDGET: u32 = 6_000_000;

/// One idle call of the scan: its window, the assertion the scan had reached at its entry and the entries found at its
/// return.
#[derive(Clone, Copy, Debug)]
pub struct Call {
    pub window: Exact,
    pub next: u16,
    pub found: u8,
}

/// What one landing's scan cost.
#[derive(Clone, Debug)]
pub struct Listed {
    pub first_row: Option<Exact>,
    pub whole: Exact,
    pub calls: Vec<Call>,
    pub found: u8,
    pub frames: usize,
    /// The idle calls up to and including the one whose blit showed the first row.
    pub first_calls: usize,
    /// The assertion at the head of the list when the first row was shown.
    pub head: Option<u16>,
}

impl Listed {
    pub fn longest(&self) -> Call {
        *self
            .calls
            .iter()
            .max_by_key(|c| c.window.cost)
            .expect("an idle call")
    }

    /// The longest of the idle calls before the first row is shown, that one included.
    pub fn longest_to_first_row(&self) -> Call {
        *self.calls[..self.first_calls]
            .iter()
            .max_by_key(|c| c.window.cost)
            .expect("an idle call before the first row")
    }
}

/// The block of the scan in MCWORK: the assertion it has reached, the entries found, whether it is done and whether the
/// title shows the mark.
fn block(list: &mut Lister) -> Option<(u16, u8, bool, bool)> {
    let (_, work) = appvar_in(list, "MCWORK")?;
    let at = list.run.shell.app.label("EG_SIZE") as usize;
    Some((
        u16::from_le_bytes([work[at], work[at + 1]]),
        work[at + 2],
        work[at + 3] != 0,
        work[at + 6] != 0,
    ))
}

/// The assertion the list the scan builds holds first.
fn list_head(list: &mut Lister) -> Option<u16> {
    let (_, work) = appvar_in(list, "MCWORK")?;
    let at = (list.run.shell.app.label("EG_SIZE") + list.run.shell.app.label("CB_LIST")) as usize;
    Some(u16::from_le_bytes([work[at], work[at + 1]]))
}

/// Steps the machine until the instruction at `ret`, in RAM where the far call's trampoline returns to, is next with the
/// return address popped. Called at the entry of the callee, with the return address on top of the stack.
pub fn through_call(m: &mut mcemu::Machine, ret: u16, handled: &mut Handled) -> bool {
    let after = m.regs().sp + 2;
    for _ in 0..20_000_000 {
        if step_counting_to(m, ret, after, handled) {
            return true;
        }
    }
    false
}

pub fn mark(list: &mut Lister, handled: Handled) -> Mark {
    Mark {
        clock: list.run.m().clock(),
        handled,
        calls: 0,
    }
}

/// Presses F4 on the theorem screen and follows the machine through the landing and the scan to the blit that takes the
/// mark down. The first blit after the landing that shows a found row is the figure of `first_row`.
pub fn list_costs(w: &mut Walker) -> Listed {
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let entered = tap_counting(&mut w.list, crate::shellrig::F4);
    let mut handled = entered.handled;
    let (arm, idle) = {
        let app = &w.list.run.shell.app;
        (app.label("app_arm"), app.label("try_idle_far"))
    };
    let redraw = w.list.run.shell.app.label("SCR_REDRAW") as u8;
    assert!(
        run_counting(w.list.run.m(), arm, 20_000_000, &mut handled),
        "the key's frame was not drawn"
    );
    let mut last_blit = mark(&mut w.list, handled);
    let (mut landing, mut first_row, mut frames) = (None, None, 1);
    let (mut first_calls, mut head) = (0, None);
    let mut calls = Vec::new();
    for _ in 0..20_000 {
        assert!(
            run_counting(w.list.run.m(), idle, 20_000_000, &mut handled),
            "no idle call came"
        );
        let entry = mark(&mut w.list, handled);
        let live = live_frame_of(&mut w.list);
        let settled = live[0] == crate::try_screen::KIND_TRY && live[PHASE] == SETTLED;
        let before = block(&mut w.list);
        if settled && landing.is_none() {
            landing = Some(last_blit);
        }
        let (sp, interrupts, ports) = {
            let m = w.list.run.m();
            (m.regs().sp, m.regs().iff1, [5, 6, 7].map(|p| m.in_port(p)))
        };
        let back = ram_pages(w.list.run.m(), sp, 2);
        let ret = u16::from_le_bytes([back[0], back[1]]);
        assert!(
            through_call(w.list.run.m(), ret, &mut handled),
            "the idle call did not return"
        );
        {
            let m = w.list.run.m();
            assert_eq!(
                m.regs().iff1,
                interrupts,
                "the call leaves the interrupt state"
            );
            assert_eq!(
                [5, 6, 7].map(|p| m.in_port(p)),
                ports,
                "the call leaves the memory ports"
            );
            assert_eq!(
                m.regs().sp,
                sp + 2,
                "the call leaves the stack as it found it"
            );
        }
        let returned = mark(&mut w.list, handled);
        let drew = (w.list.run.m().regs().af >> 8) as u8 == redraw;
        let after = block(&mut w.list);
        if drew {
            assert!(
                run_counting(w.list.run.m(), arm, 20_000_000, &mut handled),
                "the frame was not drawn"
            );
            last_blit = mark(&mut w.list, handled);
            frames += 1;
        }
        if !settled {
            continue;
        }
        let (next, ..) = before.expect("the workspace");
        let (_, found, done, shown) = after.expect("the workspace");
        calls.push(Call {
            window: entry.to(&returned),
            next,
            found,
        });
        let start = landing.expect("the landing");
        if drew && found > 0 && first_row.is_none() {
            first_row = Some(start.to(&last_blit));
            first_calls = calls.len();
            head = list_head(&mut w.list);
            let rows = w.frame()[9] as usize;
            let frame = w.list.run.frame();
            assert!(
                frame[12 * 8 * (2 + rows)..12 * 56].iter().any(|&b| b != 0),
                "the blit that first counts a candidate draws a row"
            );
        }
        if done {
            assert!(!shown, "the mark is down when the scan is done");
            let end = if drew { last_blit } else { returned };
            return Listed {
                first_row,
                whole: start.to(&end),
                calls,
                found,
                frames,
                first_calls,
                head,
            };
        }
    }
    panic!("the scan did not end");
}

/// The median, the 99th percentile and the worst of `v`.
pub fn spread(v: &mut [u32]) -> [u32; 3] {
    v.sort_unstable();
    let at = |p: usize| v[(v.len() - 1) * p / 100];
    [at(50), at(99), v[v.len() - 1]]
}

/// What the scan of the fixture's goals costs, each figure within `within`'s band: found, first row, whole list, idle calls
/// and the longest call. The reference OS rig plants the status table MCSTAT before the list opens (e0cf4e40, which came
/// after the pins of 2769f5c5 and before those of a4590c2d), so each idle call's ts_find walks one entry more and each row
/// drawn reads the table through the OS. Measured on this head with the table planted and without it, for `five`, `kl` and
/// `big`: the first row costs 4,918 more with the table (207,908 against 202,990, 205,038 against 200,120, 205,922 against
/// 201,004), the longest call 1,066 more, and the whole list 20,966, 24,164 and 226,704 more, which is 1,066 an idle call
/// (7, 10 and 200) and 13,504 whatever the goal: four rows drawn in the window at 2,824 each and 2,208 for the title's two
/// patches, not split. The first row of `five` without the table is 39 T-states over the 202,951 pinned at 2769f5c5, so
/// the landing's mark estimate (939bc3f7) and everything else since add at most 39 to it; the 4,918 is the table's.
///
/// Against main's database-order figures (five 207,869, 973,353 and 120,014; kl 204,999, 1,272,685 and 143,479; big
/// 205,883, 13,320,253 and 120,017) the first rows are 11,487, 11,329 and 2,448 less: the first slice's lib_scan walks the
/// bare run's first entry where main walked the rules of other roots first, 13,063 less in `big`'s, and its eg_try is 6,032
/// more. The whole lists are 47,568, 64,966 and 1,060,939 more, 5,305 a call for `big`'s 200 calls: each call reads the run
/// starts and the count through lr_rd before it walks. The longest calls are 5,334 more, the same call.
///
/// Every first row is 120 T-states and every whole list 240 below the figures with the third key's label: the shorter copy of the
/// draws, the first row's and the last frame's. The longest calls draw nothing and do not move.
///
/// The pins hold the rig's status table (one more entry in the OS's symbol table for each lookup, create and delete in the
/// window) and the Z80's 418 for each row drawn. `five`: first row 196,382 to 196,843 (table 43, Z80 418), whole list
/// 1,020,921 to 1,022,900 (307, 1,672), longest call 125,348 to 125,393 (45, 0). `kl`: 193,670 to 194,746 (43, 1,033),
/// 1,337,651 to 1,340,995 (442, 2,902), 148,813 to 148,858 (45, 0). `big`: 203,435 to 204,513 (45, 1,033), 14,381,192 to
/// 14,393,709 (9,000, 3,517), 125,351 to 125,396 (45, 0).
const FIXTURE: [(&str, u8, u32, u32, usize, u32); 3] = [
    ("five", 6, 196_723, 1_022_660, 7, 125_393),
    ("kl", 9, 194_626, 1_340_755, 10, 148_858),
    ("big", 200, 204_393, 14_393_469, 200, 125_396),
];

/// The fixture's goals on the reference OS: the lists of `five`, `kl` and `big`. The first row is shown by the blit of the
/// slice that finds the first hit, which also puts the mark up.
#[test]
#[ignore = "needs the reference ROM image"]
fn the_scan_of_the_fixture_goals_costs_what_it_prints() {
    use crate::list_rig::within;
    use crate::try_cands::prepared;
    for (name, found, first, whole, calls, longest) in FIXTURE {
        let mut w = prepared(true, name, &[], (&[], &[]));
        let listed = list_costs(&mut w);
        let long = listed.longest();
        let row = listed.first_row.expect("a row is shown");
        println!(
            "SCANFIX {name}: found {} first row {} whole {} calls {} frames {} longest {} at assertion {} with {} found, interrupts {} {} {}",
            listed.found,
            row.cost,
            listed.whole.cost,
            listed.calls.len(),
            listed.frames,
            long.window.cost,
            long.next,
            long.found,
            row.interrupts,
            listed.whole.interrupts,
            long.window.interrupts
        );
        assert_eq!(listed.found, found, "{name}: the entries found");
        assert_eq!(listed.calls.len(), calls, "{name}: the idle calls");
        assert!(row.whole <= FIRST_ROW_BUDGET, "{name}: the first row");
        within(&format!("{name}: first row"), row.cost, first);
        within(&format!("{name}: whole list"), listed.whole.cost, whole);
        within(&format!("{name}: longest call"), long.window.cost, longest);
    }
}

/// Every this many of ring's saved prefixes is a landing of the sample, with raleqbi1dv's step 1 added.
const EVERY: usize = 270;

/// One landing of ring's sample: the theorem, the step the prefix is cut at and what the scan cost.
pub struct Landing {
    pub label: String,
    pub step: usize,
    pub listed: Listed,
}

/// The scan of every landing of the sample over ring's saved prefixes, taken on the reference OS, each landing's list the
/// model's (the next key follows the scan to its end and compares).
pub fn ring_landings() -> Vec<Landing> {
    use crate::sweep_rig::Sweep;
    use crate::try_prefixes::{each_prefix, prefixes};
    let sweep = Sweep::shipped("ring");
    let all = prefixes(&sweep);
    let named = all
        .iter()
        .position(|p| p.label == "raleqbi1dv" && p.close.step == 1)
        .expect("raleqbi1dv step 1");
    let picked: Vec<&crate::try_prefixes::Prefix> = all
        .iter()
        .enumerate()
        .filter(|&(i, _)| i % EVERY == 0 || i == named)
        .map(|(_, p)| p)
        .collect();
    let mut out = Vec::new();
    each_prefix(&sweep, true, &picked, &mut |w, p| {
        crate::try_sweeps::plant_prefix(w, &p.close);
        let listed = list_costs(w);
        println!(
            "SCANRING {} step {}: found {} first row {:?} after {} idle calls, whole {} calls {} longest {} at {}",
            p.label,
            p.close.step,
            listed.found,
            listed.first_row.map(|e| e.cost),
            listed.first_calls,
            listed.whole.cost,
            listed.calls.len(),
            listed.longest().window.cost,
            listed.longest().next
        );
        out.push(Landing {
            label: p.label.clone(),
            step: p.close.step,
            listed,
        });
        assert!(w.key(crate::shellrig::CLEAR, Key::Clear), "CLEAR leaves");
        crate::try_sweeps::delete_log(w, p.close.theorem);
    });
    out
}

/// Ring's 63 landings: the median, the 99th percentile and the worst of the first row, the whole list, the longest idle
/// call and the count of idle calls, each within `within`'s band.
///
/// First row, main's 231,416, 286,012 and 319,110: main's first call walked 32 assertions in database order and found a
/// hit in the first of them for the median goal (ax-mp, assertion 0), so one call showed the row. The walk now begins with
/// the larger conclusions of the root's run, and the first row waits for the first hit in it: the median landing shows it
/// after 2 idle calls (26 of the 63 after 1), the 99th percentile after 9 and the worst after 11, 1,479,486 and 1,511,318.
/// Of raleqbi1dv step 1's 763,876, the 8 calls to its first row are 625,868 and the 138,008 outside them (the landing's
/// blit to the first call, the blit of the row) are main's too. The walk to its first hit, place 1786 of 2,010, is 944
/// entries skipped for the bound at 101 T-states, 836 refused by their bytes at 187, 6 compared and rejected at about 3,962
/// and the hit at 4,779: 95,344 + 156,332 + 23,772 + 4,779 = 280,227. The calls add about 32,000 each beyond their entries
/// (lib_scan's fixed part, 13,650, and try_idle's own work), 7 x 32,000 for the calls with no hit, and the eighth call
/// is 133,892 for its 36 entries because it tries the hit and draws the row.
/// Whole list, main's 19,874,447, 43,539,252 and 47,961,819: the same hits are tried and drawn, so the difference is
/// the walk. For raleqbi1dv main's 20,878,293 over 166 calls is now 19,166,449 over 148: the walk is 998 skipped, 866
/// refused and 146 compared (6 rejected and 140 hits) entries, 955,572 T-states by the class costs, where main compared
/// every assertion below the bound in a call of 32 and a call costs about 32,000 beyond its entries: 18 fewer calls are
/// 0.58 million of the 1.89 million, and the 1,337 entries below the bound that are not hits cost main the rest, about
/// 1,000 each against 101 or 187 now. Calls, main's 185, 262 and 276 against 150, 214 and 214, fall for the same reason:
/// a call buys 256 units, which is 256 entries when they are skipped or refused and 32 when they are compared.
///
/// The first row's median is 339,187 less the rig's status table and the Z80: the table adds 6,066 (one more entry in the OS's
/// symbol table for each lookup, create and delete in the window) and the Z80 418, the row's lookup of 338 and ty_status.
/// The other pins, from 1,465,330 (first row p99), 18,989,091, 37,095,750 and 42,107,113 (whole list) and 177,021, 443,956 and
/// 661,143 (longest call): the first row's p99 takes 13,738 from the table and 418 from the Z80; the whole lists take
/// 175,686, 201,184 and 227,122 and 1,672, 1,254 and 1,672; the longest calls 1,096 each and nothing from the Z80, which
/// draws no row in them.
const RING_FIRST: [u32; 3] = [345_551, 1_479_366, 1_511_198];
const RING_WHOLE: [u32; 3] = [19_166_209, 37_297_948, 42_335_667];
const RING_LONGEST: [u32; 3] = [178_117, 445_052, 662_239];
const RING_CALLS: [u32; 3] = [150, 214, 214];
/// raleqbi1dv step 1, the median goal: first row, whole list, idle calls and longest call. Main's were 233,005,
/// 20,878,293, 166 and 223,248; the account is above, the longest call is 5,595 over main's, of which 5,305 is the
/// reads of the run starts every call makes.
const RALEQBI1DV: (u32, u32, usize, u32) = (776_854, 19_166_209, 148, 229_939);

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn the_scan_over_ring_landings_costs_what_it_prints() {
    use crate::list_rig::within;
    let all = ring_landings();
    assert_eq!(all.len(), 63, "the landings of the sample");
    let found: Vec<u8> = all.iter().map(|l| l.listed.found).collect();
    let few = found.iter().filter(|&&f| f < 10).count();
    let many = found.iter().filter(|&&f| f >= 100).count();
    println!(
        "SCANRING {} landings, {few} with fewer than 10 candidates, {many} with 100 or more, {} to {}",
        all.len(),
        found.iter().min().unwrap(),
        found.iter().max().unwrap()
    );
    assert_eq!((few, many), (1, 37), "the sample spans few to many");
    assert!(
        *found.iter().min().unwrap() >= 1 && *found.iter().max().unwrap() == 200,
        "every landing lists something and the cap is reached"
    );
    for l in &all {
        let row = l.listed.first_row.expect("a row is shown");
        assert!(
            row.whole <= FIRST_ROW_BUDGET,
            "{} step {}: the first row took {}",
            l.label,
            l.step,
            row.whole
        );
    }
    let mut first: Vec<u32> = all
        .iter()
        .filter_map(|l| l.listed.first_row.map(|e| e.cost))
        .collect();
    let mut whole: Vec<u32> = all.iter().map(|l| l.listed.whole.cost).collect();
    let mut longest: Vec<u32> = all.iter().map(|l| l.listed.longest().window.cost).collect();
    let mut calls: Vec<u32> = all.iter().map(|l| l.listed.calls.len() as u32).collect();
    let got = [
        spread(&mut first),
        spread(&mut whole),
        spread(&mut longest),
        spread(&mut calls),
    ];
    println!(
        "SCANRING first row {:?}, whole {:?}, longest call {:?}, idle calls {:?}",
        got[0], got[1], got[2], got[3]
    );
    for (i, what) in ["median", "p99", "worst"].iter().enumerate() {
        within(&format!("first row {what}"), got[0][i], RING_FIRST[i]);
        within(&format!("whole list {what}"), got[1][i], RING_WHOLE[i]);
        within(&format!("longest call {what}"), got[2][i], RING_LONGEST[i]);
        assert_eq!(got[3][i], RING_CALLS[i], "idle calls {what}");
    }
    let named = all
        .iter()
        .find(|l| l.label == "raleqbi1dv" && l.step == 1)
        .expect("raleqbi1dv step 1 is in the sample");
    let l = &named.listed;
    println!(
        "SCANRING raleqbi1dv step 1: found {} first row {} whole {} calls {} longest {}, interrupts {}",
        l.found,
        l.first_row.unwrap().cost,
        l.whole.cost,
        l.calls.len(),
        l.longest().window.cost,
        l.whole.interrupts
    );
    let to_row: Vec<u32> = l.calls[..l.first_calls]
        .iter()
        .map(|c| c.window.cost)
        .collect();
    println!(
        "SCANRING raleqbi1dv step 1: {} calls to the first row cost {} ({to_row:?}), {} outside them",
        l.first_calls,
        to_row.iter().sum::<u32>(),
        l.first_row.unwrap().cost - to_row.iter().sum::<u32>()
    );
    assert_eq!((l.found, l.calls.len()), (139, RALEQBI1DV.2));
    within(
        "raleqbi1dv first row",
        l.first_row.unwrap().cost,
        RALEQBI1DV.0,
    );
    within("raleqbi1dv whole list", l.whole.cost, RALEQBI1DV.1);
    within(
        "raleqbi1dv longest call",
        l.longest().window.cost,
        RALEQBI1DV.3,
    );
}

/// The longest idle call over the whole list of any of these goals: the eg_try of ovmpodxf for grpinva (711,115 of it, of
/// which eg_close_equal takes 478,449), with the 93 entries before it in the same call (66,078 in lib_scan). Section order
/// puts ovmpodxf in row 3 and database order in row 193, so main's list holds it too, at 755,837 for the call that walks
/// the 7 entries before it; main's worst call over the same goal is 778,433, at another assertion. The call is 17,488 over
/// that: a refused entry costs 1 unit and a call walks up to 256 of them where main's walked 32 assertions. The table adds
/// 1,163 to the call and the Z80 nothing.
const LONGEST_OVER_LIST: u32 = 795_921;

/// The goals the scan should find slowest in ring, each a theorem and the step of its proof the screen offers the goal at.
const WORST: [(&str, usize); 32] = [
    ("onprc", 3),
    ("rngdir", 43),
    ("tfrlem13", 3),
    ("tfrlem5", 11),
    ("o2timesd", 37),
    ("cbvraldva2", 0),
    ("caovdirg", 0),
    ("axc11rv", 0),
    ("grpinvalem", 0),
    ("grpinva", 0),
    ("grpinvid1", 7),
    ("00id", 3),
    ("tfrlem11", 56),
    ("riota2f", 5),
    ("riota2df", 0),
    ("eqfnfv", 0),
    ("ringcomlem", 10),
    ("grpinvf", 0),
    ("mgmidcl", 6),
    ("mgmlrid", 7),
    ("ringgrpd", 0),
    ("grpinva", 43),
    ("grpinvalem", 34),
    ("iscmnd", 0),
    ("mp2", 1),
    ("mp2b", 1),
    ("a1i", 0),
    ("ax1w", 0),
    ("mp1i", 0),
    ("a2i", 0),
    ("mpd", 0),
    ("imim2i", 1),
];

/// What the scan costs for each of `WORST`: the landing's blit to the first row's, the idle calls to it, the longest of
/// them, and the whole list. Pinned from the printed figures as (theorem, step, first row, calls, longest, whole). Against
/// main's figures each first row is 13,142 to 39,414 more, a whole list 15,395 to 418,450 more and the longest call 1,111 to
/// 2,066 more, the calls the same: the rig's status table adds one entry to the OS's symbol table for each lookup, create and
/// delete in the window, and the Z80 adds 418 for each row the list draws: 418 to a first row, 1,254 to a whole list of three
/// rows and 1,672 to one of four (mp2b's two rows 836), and nothing to a call that draws none.
const WORST_COSTS: [(&str, usize, u32, usize, u32, u32); 32] = [
    ("onprc", 3, 2_687_545, 24, 154_934, 20_699_068),
    ("rngdir", 43, 3_663_694, 17, 323_640, 43_700_227),
    ("tfrlem13", 3, 2_074_971, 18, 169_378, 21_832_565),
    ("tfrlem5", 11, 3_660_771, 17, 420_330, 40_441_143),
    ("o2timesd", 37, 2_371_586, 15, 250_379, 31_664_334),
    ("cbvraldva2", 0, 2_041_710, 16, 215_898, 21_574_133),
    ("caovdirg", 0, 2_379_679, 14, 238_633, 33_879_733),
    ("axc11rv", 0, 2_007_812, 15, 182_189, 23_503_312),
    ("grpinvalem", 0, 1_701_867, 12, 227_356, 40_516_762),
    ("grpinva", 0, 1_730_395, 12, 239_692, 46_592_201),
    ("grpinvid1", 7, 1_800_068, 11, 238_175, 30_936_807),
    ("00id", 3, 1_707_750, 11, 208_021, 28_414_795),
    ("tfrlem11", 56, 1_754_004, 11, 192_682, 32_786_876),
    ("riota2f", 5, 1_584_656, 11, 169_348, 29_351_219),
    ("riota2df", 0, 1_553_702, 11, 181_402, 33_932_471),
    ("eqfnfv", 0, 1_560_024, 11, 167_086, 27_807_832),
    ("ringcomlem", 10, 935_615, 8, 170_789, 19_659_960),
    ("grpinvf", 0, 864_774, 8, 142_993, 16_198_046),
    ("mgmidcl", 6, 949_211, 8, 202_043, 19_786_805),
    ("mgmlrid", 7, 949_566, 8, 202_043, 19_787_624),
    ("ringgrpd", 0, 909_172, 8, 165_506, 17_996_454),
    ("grpinva", 43, 901_357, 8, 185_950, 26_154_882),
    ("grpinvalem", 34, 899_871, 8, 180_942, 25_009_262),
    ("iscmnd", 0, 943_352, 8, 209_747, 22_233_646),
    ("mp2", 1, 659_290, 8, 124_291, 751_825),
    ("mp2b", 1, 664_035, 8, 127_981, 952_945),
    ("a1i", 0, 650_282, 8, 116_217, 1_094_362),
    ("ax1w", 0, 727_151, 9, 100_265, 1_347_659),
    ("mp1i", 0, 632_490, 8, 100_577, 1_280_694),
    ("a2i", 0, 745_233, 9, 108_160, 1_501_186),
    ("mpd", 0, 631_533, 8, 100_577, 1_405_119),
    ("imim2i", 1, 743_919, 9, 113_789, 1_622_202),
];

/// The goals of `WORST` as prefixes in the library's order: a step of 0 is the theorem's own goal, with nothing saved.
pub fn worst_prefixes(all: &[crate::try_prefixes::Prefix]) -> Vec<crate::try_prefixes::Prefix> {
    use crate::sweep_rig::Close;
    use crate::try_prefixes::Prefix;
    let mut out = Vec::new();
    for &(label, step) in &WORST {
        let of = |k: usize| all.iter().find(|p| p.label == label && p.close.step == k);
        let theorem = of(1)
            .or(of(2))
            .expect("a prefix of the theorem")
            .close
            .theorem;
        out.push(match of(step) {
            Some(p) => Prefix {
                close: Close {
                    theorem,
                    step,
                    hyp: 0,
                    prefix: p.close.prefix.clone(),
                    after: Vec::new(),
                    leading: false,
                },
                label: label.to_string(),
                stats: None,
                next: p.next,
            },
            None => {
                assert_eq!(step, 0, "{label} step {step} is a saved prefix");
                Prefix {
                    close: Close {
                        theorem,
                        step,
                        hyp: 0,
                        prefix: Vec::new(),
                        after: Vec::new(),
                        leading: false,
                    },
                    label: label.to_string(),
                    stats: None,
                    next: (0, 0),
                }
            }
        });
    }
    out.sort_by_key(|p| (p.close.theorem, p.close.step));
    out
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn the_scan_over_the_slowest_ring_goals_costs_what_it_prints() {
    use crate::list_rig::within;
    use crate::sweep_rig::Sweep;
    use crate::try_prefixes::{each_prefix, prefixes};
    let sweep = Sweep::shipped("ring");
    let lib = lib_of(sweep.built);
    let all = prefixes(&sweep);
    let picked = worst_prefixes(&all);
    assert_eq!(picked.len(), WORST.len(), "every goal is reached");
    let refs: Vec<&crate::try_prefixes::Prefix> = picked.iter().collect();
    let mut got: Vec<(String, usize, u32, usize, u32, u32)> = Vec::new();
    let mut calls: Vec<(u32, String, usize)> = Vec::new();
    each_prefix(&sweep, true, &refs, &mut |w, p| {
        crate::try_sweeps::plant_prefix(w, &p.close);
        let listed = list_costs(w);
        calls.push((listed.longest().window.cost, p.label.clone(), p.close.step));
        let row = listed.first_row.expect("a row is shown");
        let long = listed.longest_to_first_row();
        let model = w.list.ui.candidates();
        let head = listed.head.expect("a list head at the first row");
        assert_eq!(
            lib.label(usize::from(head)),
            model.first().expect("the model lists a candidate").0,
            "{} step {}: the first row is the model's first candidate",
            p.label,
            p.close.step
        );
        assert!(
            row.whole <= FIRST_ROW_BUDGET,
            "{} step {}",
            p.label,
            p.close.step
        );
        println!(
            "SCANWORST {} step {}: found {} first row {} idle calls to it {} longest to it {} (at {}) whole {} calls {} longest {}",
            p.label,
            p.close.step,
            listed.found,
            row.cost,
            listed.first_calls,
            long.window.cost,
            long.next,
            listed.whole.cost,
            listed.calls.len(),
            listed.longest().window.cost
        );
        got.push((
            p.label.clone(),
            p.close.step,
            row.cost,
            listed.first_calls,
            long.window.cost,
            listed.whole.cost,
        ));
        assert!(w.key(crate::shellrig::CLEAR, Key::Clear), "CLEAR leaves");
        if crate::try_use::appvar(w, &crate::try_use::log_name(p.close.theorem)).is_some() {
            crate::try_sweeps::delete_log(w, p.close.theorem);
        }
    });
    assert_eq!(got.len(), WORST.len(), "every goal was measured");
    let (cost, label, step) = calls.iter().max().expect("a call").clone();
    println!("SCANWORST longest call over a whole list: {cost} at {label} step {step}");
    assert_eq!(
        (label.as_str(), step),
        ("grpinva", 0),
        "the goal of the longest call"
    );
    within(
        "the longest call over a whole list",
        cost,
        LONGEST_OVER_LIST,
    );
    let mut first: Vec<u32> = got.iter().map(|g| g.2).collect();
    let mut whole: Vec<u32> = got.iter().map(|g| g.5).collect();
    let mut longest: Vec<u32> = got.iter().map(|g| g.4).collect();
    println!(
        "SCANWORST first row {:?}, whole {:?}, longest call to it {:?}",
        spread(&mut first),
        spread(&mut whole),
        spread(&mut longest)
    );
    for g in &got {
        let pin = WORST_COSTS
            .iter()
            .find(|c| (c.0, c.1) == (g.0.as_str(), g.1))
            .unwrap_or_else(|| panic!("{} step {} has pinned costs", g.0, g.1));
        within(&format!("{} step {}: first row", g.0, g.1), g.2, pin.2);
        assert_eq!(
            g.3, pin.3,
            "{} step {}: idle calls to the first row",
            g.0, g.1
        );
        within(
            &format!("{} step {}: longest call to it", g.0, g.1),
            g.4,
            pin.4,
        );
        within(&format!("{} step {}: whole list", g.0, g.1), g.5, pin.5);
    }
}

/// One idle call of the scan traced an instruction at a time from its entry to the end of the blit it asks for, if any,
/// with the interrupts masked, and split by routine.
fn traced_slice(w: &mut Walker, pick: usize) -> (u32, bool, crate::profile::Profile) {
    use crate::profile::{Step, Trace, profile};
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let entered = tap_counting(&mut w.list, crate::shellrig::F4);
    let mut handled = entered.handled;
    let (arm, idle) = {
        let app = &w.list.run.shell.app;
        (app.label("app_arm"), app.label("try_idle_far"))
    };
    let redraw = w.list.run.shell.app.label("SCR_REDRAW") as u8;
    assert!(run_counting(w.list.run.m(), arm, 20_000_000, &mut handled));
    let mut settled_calls = 0;
    for _ in 0..20_000 {
        assert!(run_counting(w.list.run.m(), idle, 20_000_000, &mut handled));
        let live = live_frame_of(&mut w.list);
        let settled = live[0] == crate::try_screen::KIND_TRY && live[PHASE] == SETTLED;
        let sp = w.list.run.m().regs().sp;
        let back = ram_pages(w.list.run.m(), sp, 2);
        let ret = u16::from_le_bytes([back[0], back[1]]);
        if !(settled && settled_calls == pick) {
            assert!(through_call(w.list.run.m(), ret, &mut handled));
            settled_calls += usize::from(settled);
            let drew = (w.list.run.m().regs().af >> 8) as u8 == redraw;
            if drew {
                assert!(run_counting(w.list.run.m(), arm, 20_000_000, &mut handled));
            }
            continue;
        }
        let found_before = block(&mut w.list).expect("the workspace").1;
        let m = w.list.run.m();
        m.out_port(3, 0);
        let mut steps = Vec::new();
        let mut returned = false;
        let mut drew = false;
        for _ in 0..40_000_000 {
            let regs = m.regs();
            let phys = m.physical_pc();
            let page = if phys >= 0x20_0000 {
                5
            } else {
                let p = (phys / 0x4000) as u8;
                if p <= crate::realos::BASE && crate::realos::BASE - p < 5 {
                    crate::realos::BASE - p
                } else {
                    6
                }
            };
            let op = m.read_ram(regs.pc, 2);
            steps.push(Step {
                page,
                pc: regs.pc,
                sp: regs.sp,
                op: [op[0], op[1]],
                t: m.clock(),
            });
            if returned && (!drew || (regs.pc == arm && page == 0)) {
                break;
            }
            if !returned && regs.pc == ret {
                returned = true;
                drew = (regs.af >> 8) as u8 == redraw;
                if !drew {
                    break;
                }
            }
            m.resume(1);
        }
        let total = steps.last().unwrap().t.wrapping_sub(steps[0].t);
        let found = block(&mut w.list).expect("the workspace").1;
        let names = crate::profile::Names::of(w.list.built);
        let trace = Trace { steps, status: 0 };
        return (total, found > found_before, profile(&names, &trace));
    }
    panic!("the scan did not reach the call");
}

/// One traced slice: the whole window to the end of its blit, and the inclusive T-states of ts_find (every lookup of the
/// slice and of its draw), lib_scan, eg_try and the draw's call of ui_blit.
type Traced = (u32, u32, u32, u32, u32);

/// The slices of goal `big`: the first (a hit in the window, which also puts the mark up and draws the title), the second
/// (a hit in the window) and the 51st (a hit outside it, which draws nothing). lib_scan is 15,687, 15,687 and 15,625 where
/// main's was 28,735, 10,413 and 10,276: the call's reads of the run starts are in every slice, 5,274 and 5,349 more in the
/// second and the 51st. The windows hold the rig's table and the Z80: from 201,690, 140,815 and 65,768 the first two take
/// 430 and 43 from the table and 1,033 each from the Z80, which draws a row in them, the 51st 45 from the table and nothing
/// from the Z80; lib_scan takes 15 from the table in each.
const SLICES: [(usize, &str, Traced); 3] = [
    (
        0,
        "the first, a hit in the window",
        (203_153, 55_972, 15_687, 43_975, 24_870),
    ),
    (
        1,
        "a hit in the window",
        (141_891, 41_979, 15_687, 41_090, 13_760),
    ),
    (50, "a hit outside it", (65_813, 13_993, 15_625, 32_151, 0)),
];

/// What a slice costs beside the scan and the try: ts_find, the staging copies in try_idle itself and the patch of the
/// rows with its blit, taken from a trace of the slice.
#[test]
#[ignore = "needs the reference ROM image"]
fn a_slice_costs_what_it_prints_by_routine() {
    use crate::list_rig::within;
    use crate::try_cands::prepared;
    for (pick, what, want) in SLICES {
        let mut w = prepared(true, "big", &[], (&[], &[]));
        let (total, hit, profile) = traced_slice(&mut w, pick);
        assert!(hit, "{what}: the slice found a hit");
        let inclusive = |name: &str| profile.by_name.get(name).map_or(0, |e| e.1);
        let got = (
            total,
            inclusive("ts_find"),
            inclusive("lib_scan"),
            inclusive("tyf_eg_try"),
            inclusive("ui_blit"),
        );
        println!(
            "SLICE {what}: {total} T-states, ts_find {} lib_scan {} eg_try {} blit {}, the rest {}",
            got.1,
            got.2,
            got.3,
            got.4,
            total - got.1 - got.2 - got.3 - got.4
        );
        let mut rows: Vec<(&String, &(u32, u32, u32))> = profile.by_name.iter().collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.1.1));
        for (name, (calls, inclusive, own)) in rows.iter().take(24) {
            println!("SLICE {what}: {name} calls {calls} inclusive {inclusive} own {own}");
        }
        for (name, g, w) in [
            ("total", got.0, want.0),
            ("ts_find", got.1, want.1),
            ("lib_scan", got.2, want.2),
            ("eg_try", got.3, want.3),
            ("blit", got.4, want.4),
        ] {
            within(&format!("{what}: {name}"), g, w);
        }
    }
}

/// The most bytes the stack holds below the return address of any idle call of the scan of goal `name`, each call
/// stepped an instruction at a time with the interrupts off, and the calls and the calls that found something.
fn slice_depth(real: bool, name: &str) -> (u16, usize, usize) {
    use crate::try_cands::prepared;
    let mut w = prepared(real, name, &[], (&[], &[]));
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let entered = tap_counting(&mut w.list, crate::shellrig::F4);
    let mut handled = entered.handled;
    let (arm, idle) = {
        let app = &w.list.run.shell.app;
        (app.label("app_arm"), app.label("try_idle_far"))
    };
    let redraw = w.list.run.shell.app.label("SCR_REDRAW") as u8;
    assert!(run_counting(w.list.run.m(), arm, 20_000_000, &mut handled));
    let (mut deepest, mut calls, mut hits) = (0, 0, 0);
    for _ in 0..20_000 {
        assert!(run_counting(w.list.run.m(), idle, 20_000_000, &mut handled));
        let live = live_frame_of(&mut w.list);
        let settled = live[0] == crate::try_screen::KIND_TRY && live[PHASE] == SETTLED;
        let m = w.list.run.m();
        let mut regs = m.regs();
        let (sp0, was) = (regs.sp, regs.iff1);
        let back = ram_pages(m, sp0, 2);
        let ret = u16::from_le_bytes([back[0], back[1]]);
        let found = block_found(&mut w.list);
        let m = w.list.run.m();
        regs.iff1 = 0;
        regs.iff2 = 0;
        m.set_regs(&regs);
        let mut low = sp0;
        for _ in 0..20_000_000 {
            m.resume(1);
            let r = m.regs();
            low = low.min(r.sp);
            if r.pc == ret && r.sp == sp0 + 2 {
                break;
            }
        }
        let mut after = m.regs();
        let drew = (after.af >> 8) as u8 == redraw;
        after.iff1 = was;
        after.iff2 = was;
        m.set_regs(&after);
        assert_eq!(after.pc, ret, "the call returned");
        if settled {
            deepest = deepest.max(sp0 - low);
            calls += 1;
            hits += usize::from(block_found(&mut w.list) > found);
        }
        if drew {
            assert!(run_counting(w.list.run.m(), arm, 20_000_000, &mut handled));
        }
        if settled && block(&mut w.list).is_some_and(|b| b.2) {
            return (deepest, calls, hits);
        }
    }
    panic!("the scan did not end");
}

fn block_found(list: &mut Lister) -> u8 {
    block(list).expect("the workspace").1
}

/// The stack of a slice, from its return address down, on both OSes.
fn slices_hold_their_stack(real: bool, want: u16) {
    let mut got = Vec::new();
    for name in ["five", "kl", "big"] {
        let (deepest, calls, hits) = slice_depth(real, name);
        println!("SLICESTACK {name} real {real}: {deepest} bytes over {calls} calls, {hits} found");
        assert_eq!(deepest, want, "{name}: the deepest slice");
        got.push((name, calls, hits));
    }
    assert_eq!(
        got,
        [("five", 7, 6), ("kl", 10, 9), ("big", 200, 200)],
        "the calls of each scan and the calls that found something"
    );
}

#[test]
fn a_slice_holds_its_stack_on_the_stub_os() {
    slices_hold_their_stack(false, 30);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn a_slice_holds_its_stack_on_the_reference_os() {
    slices_hold_their_stack(true, 38);
}
