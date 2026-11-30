//! What a Dist scroll costs by part on the reference OS, on the library packed for it: the pins of the six
//! scrolls, each within 2 percent and under the budget, and the split of the worst.

use crate::app::*;
use crate::dist_lib::{self, SCROLL};
use crate::dist_real::{Cost, DistRom, KEY_DOWN, KEY_UP, SCROLL_BUDGET, call, label_index};
use crate::dist_rig::*;
use crate::list_rig::within;

/// What a partial scroll costs by part: the key, dist_open, the shift of the rows, the seek to the entering row
/// with the read of its run, the pairs placed and drawn, the rest of the draw (the stage and the entry) and the
/// blit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Split {
    pub key: u32,
    pub open: u32,
    pub shift: u32,
    pub read: u32,
    pub pairs: u32,
    pub rest: u32,
    pub blit: u32,
}

impl DistRom {
    /// The same cost split into its parts, after a key that scrolled by one row and the draw that followed,
    /// whose variables still describe the entering row.
    pub fn split(&mut self, cost: Cost, down: bool) -> Split {
        let row = {
            let app = &mut self.rom.list.run.shell.app;
            let word = |app: &mut App, name: &str| {
                let at = app.label(name);
                let b = app.peek(at, 2);
                usize::from(u16::from_le_bytes([b[0], b[1]]))
            };
            word(app, "DV_TOP") + if down { 5 } else { 0 }
        };
        let open = call(&mut self.rom, "dist_open", In::default()).tstates;
        let shift = call(
            &mut self.rom,
            "far_ui_shift_rows",
            In {
                a: 1,
                bc: (6 << 8) | u16::from(!down),
                ..In::default()
            },
        )
        .tstates;
        call(&mut self.rom, "dist_open", In::default());
        let seek = call(
            &mut self.rom,
            "dist_seek",
            In {
                hl: row as u16,
                ..In::default()
            },
        )
        .tstates;
        let end = call(&mut self.rom, "dist_rowend", In::default()).tstates;
        let read = call(&mut self.rom, "dist_next", In::default()).tstates;
        call(&mut self.rom, "dist_open", In::default());
        call(
            &mut self.rom,
            "dist_seek",
            In {
                hl: row as u16,
                ..In::default()
            },
        );
        call(&mut self.rom, "dist_rowend", In::default());
        let walk = call(&mut self.rom, "dist_walk", In::default()).tstates;
        Split {
            key: cost.key,
            open,
            shift,
            read: seek + end + read,
            pairs: walk.saturating_sub(read),
            rest: cost.draw.saturating_sub(open + shift + seek + end + walk),
            blit: cost.blit,
        }
    }
}

/// What a scroll with its frame costs on the 16 rows of 6 pairs, by key and first row it starts from.
fn scroll_cost(code: u8, from: usize) -> u32 {
    match (code, from) {
        (KEY_DOWN, 0) => 186_704,
        (KEY_UP, 1) => 189_085,
        (KEY_DOWN, 5) => 186_704,
        (KEY_UP, 6) => 187_889,
        (KEY_DOWN, 9) => 187_196,
        (KEY_UP, 10) => 186_062,
        _ => panic!("no figure for key {code} from row {from}"),
    }
}

const WORST: &str = "Up from row 1";

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_a_scroll_by_one_row_on_the_packed_library_is_under_50_ms() {
    let built = dist_lib::built();
    let mut dist = DistRom::new(built, 0);
    let n = label_index(dist.lib(), SCROLL);
    let rows = rows_of(dist.lib(), n).len();
    let last = last_of(rows);
    assert!(rows >= 14, "{rows} rows");
    dist.open(n);
    let mut worst = (0, Split::default(), String::new());
    let mut scrolls = 0;
    for (what, top) in [("first", 0), ("middle", last / 2), ("last", last - 1)] {
        for (name, code, from) in [("Down", KEY_DOWN, top), ("Up", KEY_UP, top + 1)] {
            dist.show_row(from);
            dist.redraw();
            let (answer, cost) = dist.press(code);
            assert_eq!(answer, 1, "{what} {name}: scrolls");
            let patch = dist.rom.list.run.shell.app.label("scr_patch");
            assert_ne!(
                dist.rom.list.run.shell.app.peek(patch, 1)[0],
                0,
                "{what} {name}: the key asks for a partial draw"
            );
            let split = dist.split(cost, code == KEY_DOWN);
            let total = cost.key + cost.draw + cost.blit;
            println!(
                "ROM, {name} from row {from} of {rows} ({what}): {total} T-states ({:.1} ms), split {split:?}",
                f64::from(total) / 6000.0
            );
            assert!(
                total < SCROLL_BUDGET,
                "{name} from row {from}: {total} is inside the 50 ms the shipped libraries stay inside"
            );
            within(
                &format!("{name} from row {from}"),
                total,
                scroll_cost(code, from),
            );
            scrolls += 1;
            if total > worst.0 {
                worst = (total, split, format!("{name} from row {from}"));
            }
        }
    }
    assert_eq!(scrolls, 6);
    let (total, split, what) = worst;
    println!(
        "ROM, the worst scroll, {what}: {total} T-states ({:.1} ms) against {SCROLL_BUDGET}: the key {}, dist_open {}, the shift {}, the seek and the read {}, the pairs {}, the rest of the draw {}, the blit {}",
        f64::from(total) / 6000.0,
        split.key,
        split.open,
        split.shift,
        split.read,
        split.pairs,
        split.rest,
        split.blit
    );
    assert_eq!(what, WORST, "the worst scroll");
}
