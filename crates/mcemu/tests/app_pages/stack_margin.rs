//! The stack the shell has on the reference OS 2.43 and how much of it the walks leave. The OS enters the
//! app with SP at FFE3h and the symbol table starts at FE66h, so the stack may reach FE67h: 380 bytes. Each
//! walk paints the free stack below SP once the screen waits, runs the keys that reach the deepest
//! paths, and reads back the lowest byte that changed. Ignored in the default run.

use crate::built::plain;
use crate::checking_frames::proofs;
use crate::checking_real::launched;
use crate::dist_lib::{self, ALL};
use crate::dist_rig::*;
use crate::list_rig::Lister;
use crate::myp_del_watch::{key_watching, on_proofs};
use crate::myp_shots_rig::sound;
use crate::realos::{BASE, KEY_2, KEY_APPS, RealOs};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::tree_arrows::walk;
use crate::tree_rig::open_tree;
use crate::try_finish::{at_last, finish_key};
use crate::try_screen::KIND_TRY;
use mcemu::{Machine, Reached};
use mcui::Key;

/// The stack pointer the OS enters the app with.
const ENTRY_SP: u16 = 0xFFE3;
/// The stack pointer in the OS's key wait, 10 bytes below the entry's.
const KEY_WAIT_SP: u16 = 0xFFD9;
/// The first byte of the symbol table, which grows down from here.
const SYM_TABLE: u16 = 0xFE66;
/// The first byte above the symbol table, the lowest the stack may write.
const FLOOR: u16 = SYM_TABLE + 1;
/// The room the walks must leave: 16 bytes under what the deepest walk leaves.
const ROOM_FLOOR: u16 = 300;

/// Where the stack was painted from and the symbol table's first byte, which no walk may change.
struct Painted {
    top: u16,
    table: u8,
}

/// The byte `paint` leaves at `at`: neighbours differ, so a write of the neighbour's value shows.
fn mark(at: u16) -> u8 {
    (at as u8).wrapping_mul(0x9D) ^ 0xA5
}

/// Fills the free stack, FE67h up to the stack pointer, and returns the pointer. The machine runs on in
/// steps of 500 microseconds until the stack pointer is the key wait's, where the screen waits for a key in
/// the OS's halt with only the shell's and _GetKey's frames above it.
fn paint(m: &mut Machine) -> Painted {
    let mut sp = m.regs().sp;
    for _ in 0..400 {
        if sp == KEY_WAIT_SP {
            break;
        }
        assert_eq!(
            m.run_time(500).stop,
            mcemu::Stop::Limit,
            "the machine stopped"
        );
        sp = m.regs().sp;
    }
    assert_eq!(sp, KEY_WAIT_SP, "the screen waits for a key");
    let page = m.ram_page(0);
    for at in FLOOR..sp {
        page[usize::from(at - 0xC000)] = mark(at);
    }
    Painted {
        top: sp,
        table: page[usize::from(SYM_TABLE - 0xC000)],
    }
}

/// The lowest address below the painted top that no longer holds what `paint` left.
fn lowest(m: &mut Machine, from: Painted) -> u16 {
    let page = m.ram_page(0);
    assert_eq!(
        page[usize::from(SYM_TABLE - 0xC000)],
        from.table,
        "the symbol table's first byte"
    );
    (FLOOR..from.top)
        .find(|&at| page[usize::from(at - 0xC000)] != mark(at))
        .unwrap_or(from.top)
}

/// A walk's name, the bytes it writes below the entry SP and the lowest address it writes.
type Walk = (&'static str, u16, fn() -> u16);

/// SP when the OS enters the app: the app is started from the APPS menu and run to app_start.
fn entry_sp() -> u16 {
    let built = plain();
    let mut os = RealOs::boot(&built.file);
    os.tap(KEY_APPS, 150, 600);
    os.m.press_key(KEY_2);
    let at = built.label("app_start");
    let mut reached = Reached::Limit;
    for _ in 0..2000 {
        reached = os.m.run_to(BASE, at, 6_000_000);
        if reached != Reached::Vector38 {
            break;
        }
    }
    assert_eq!(reached, Reached::Target, "the app is entered");
    os.m.regs().sp
}

/// Try's last step finishes, the longest path the finish takes.
fn try_finish() -> u16 {
    let (mut w, _, label) = at_last(true, "grpinva");
    let from = paint(w.list.run.m());
    let phases = finish_key(&mut w, ENTER, Key::Enter, &label, "grpinva");
    assert_eq!(
        phases.last(),
        Some(&crate::try_pending::SETTLED),
        "the finish ended"
    );
    lowest(w.list.run.m(), from)
}

/// The Tree view of a sixteen row proof, and arrows over it.
fn tree() -> u16 {
    use Key::{Down, Left, Right, Up};
    let (mut w, _) =
        crate::try_goals::opened_with(true, "t0", &crate::try_goals::steps(&[("r6", 15)]));
    let from = paint(w.list.run.m());
    let fill = open_tree(&mut w, "the chain");
    assert_eq!(fill.outline.rows.len(), 16, "the tree has its rows");
    let keys = [
        Down, Right, Up, Up, Right, Left, Right, Left, Left, Right, Up, Right, Left, Down, Left,
        Up, Up, Up, Up, Left, Down, Left, Right, Right, Right, Down, Up, Left,
    ];
    walk(&mut w, &keys, "long tree");
    assert_eq!(
        w.list.run.top_kind(),
        KIND_TRY,
        "the Tree view is the Try screen"
    );
    let live = crate::try_pending::live_frame_of(&mut w.list);
    assert_eq!(
        live[crate::tree_rig::VIEW],
        crate::tree_rig::TREE,
        "the Tree view is shown"
    );
    lowest(w.list.run.m(), from)
}

/// My proofs: Del and Yes on a proof in RAM, which enters ts_delete and the OS's delete once each.
fn my_proofs_delete() -> u16 {
    let mut w = on_proofs(true, &[sound("tp1", 3), sound("tp2", 3)]);
    assert_eq!(w.list.run.top_kind(), KIND_MYPROOFS);
    let from = paint(w.list.run.m());
    key_watching(&mut w, F5, Key::F5);
    let (_, hits) = key_watching(&mut w, F1, Key::F1);
    assert_eq!(
        hits,
        [1, 1],
        "Yes enters ts_delete and the OS's delete once"
    );
    lowest(w.list.run.m(), from)
}

/// My proofs: Open on a proof in the archive, which the app refuses with a notice.
fn my_proofs_open_refused() -> u16 {
    let mut w = on_proofs(true, &[sound("tp1", 3).archived()]);
    let from = paint(w.list.run.m());
    key_watching(&mut w, ENTER, Key::Enter);
    assert_eq!(
        w.list.run.top_kind(),
        KIND_NOTICE,
        "the archived proof is refused"
    );
    lowest(w.list.run.m(), from)
}

/// The check of the whole stage from the Libraries screen, which creates the status table and writes every value.
fn check() -> u16 {
    let mut run = launched(proofs(), 0, &[]);
    let from = paint(run.m());
    let count = crate::table::header_of(&crate::fixture::proofs()).1;
    let done = crate::checking_real::run_stage(&mut run, usize::from(count));
    assert!(
        done.values[..usize::from(count)].iter().all(|&v| v != 0),
        "every assertion of the stage has a value"
    );
    assert_eq!(run.top_kind(), KIND_CHECKING, "the checking screen");
    lowest(run.m(), from)
}

/// Dist: the scroll to the last row and back on the library with the most rows.
fn dist() -> u16 {
    let built = dist_lib::built();
    let lib = lib_of(built);
    let n = index_of(&lib, ALL);
    let rows = rows_of(&lib, n).len();
    let mut list = Lister::on_rom_of(built, 0);
    list.open_on_rom();
    let mut walker = Walker::new(list, 0, built);
    walker.gap = 600_000;
    walker.mirrored = false;
    walker.goto(n);
    walker.hold_preview();
    walker.open();
    open_dist(&mut walker);
    assert_eq!(app_rows(&mut walker), rows);
    let from = paint(walker.list.run.m());
    let last = last_of(rows);
    for step in 1..=last {
        assert!(press(&mut walker, DOWN, Key::Down), "Down to {step}");
    }
    assert_eq!(walker.list.run.top_kind(), KIND_DIST, "the Dist screen");
    assert_eq!(
        frame_of(&mut walker)[4..6],
        (last as u16).to_le_bytes(),
        "the last first row is shown"
    );
    for step in (0..last).rev() {
        assert!(press(&mut walker, UP, Key::Up), "Up to {step}");
    }
    assert_eq!(
        frame_of(&mut walker)[4..6],
        [0, 0],
        "the first row is shown"
    );
    lowest(walker.list.run.m(), from)
}

/// Find: a label typed on the keypad over ring's list.
fn find() -> u16 {
    let mut list = Lister::on_rom(crate::list_real::RING);
    list.open_on_rom();
    let labels = crate::list_find_rig::labels_of(list.built);
    let item = list.items()[0];
    let from = paint(list.run.m());
    list.f2();
    let typed: String = labels[item].chars().take(8).collect();
    list.type_text(&typed);
    assert!(!list.find().missed, "the label is found");
    lowest(list.run.m(), from)
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn the_deepest_walks_leave_the_room_the_header_states() {
    assert_eq!(entry_sp(), ENTRY_SP, "SP when the OS enters the app");
    let walks: [Walk; 7] = [
        ("the check", 64, check),
        ("Try finish", 52, try_finish),
        ("the Tree view", 52, tree),
        ("My proofs Del and Yes", 48, my_proofs_delete),
        (
            "My proofs Open on an archived proof",
            26,
            my_proofs_open_refused,
        ),
        ("Dist", 32, dist),
        ("Find", 34, find),
    ];
    let mut low = ENTRY_SP;
    for (name, depth, walk) in walks {
        let at = walk();
        println!(
            "{name}: lowest stack write {at:04X}, {} bytes below the entry SP",
            ENTRY_SP - at
        );
        assert_eq!(ENTRY_SP - at, depth, "{name}: bytes below the entry SP");
        low = low.min(at);
    }
    let room = low - FLOOR;
    println!(
        "lowest stack write {low:04X}, {} bytes below the entry SP, room left {room} bytes",
        ENTRY_SP - low
    );
    assert!(room >= ROOM_FLOOR, "room left {room}, floor {ROOM_FLOOR}");
}
