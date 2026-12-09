//! What the My proofs screen costs and the stack it uses: the enter with 0, 1, 6 and 16 proofs, the draw with six rows, a key
//! that moves inside the window and one that scrolls, and the first frame from the key on Libraries to the blit, printed on
//! passing runs.

use crate::list_rig::Plant;
use crate::myp_frames::mixed;
use crate::myp_rig::*;
use crate::screen::{depth, stub};
use mcui::Key;

/// 100 ms at 6 MHz.
const FIRST_FRAME: u32 = 600_000;
/// 300 ms.
const FIRST_FRAME_STOP: u32 = 1_800_000;
/// 50 ms.
const MOVE_STOP: u32 = 300_000;

pub struct Figures {
    pub enter: u32,
    pub draw: u32,
    pub blit: u32,
    pub down: u32,
    pub scroll: u32,
    pub libs_key: u32,
    pub stack: (u16, u16, u16),
}

pub fn measure(real: bool, plants: &[Plant], what: &str) -> Figures {
    let mut s = open(real, plants);
    let stack_at = s.c.app.label("SCR_STACK");
    let last = s.c.app.label("STAGE_COUNT") as u8;
    s.c.m().load_ram(stack_at, &[1, last, 0]);
    let libs_key = stub(&mut s.c, "libs_key", 5, stack_at, false);
    let enter = s.call("myp_enter_far", 0xA5);
    assert_eq!(enter.status(), 0, "{what}");
    let draw = s.call("myp_draw_far", 0xA5);
    let blit = stub(&mut s.c, "far_ui_blit", 0, 0, false);
    s.same_frame(what);
    let (action, down) = s.key(2);
    let rows = plants.len();
    assert_eq!(action, u8::from(rows > 1), "{what}: a move");
    let key_stack = depth(&down);
    let mut scroll = down.tstates;
    if rows > 7 {
        for _ in 0..6 {
            s.key(2);
        }
        let (action, back) = s.key(2);
        assert_eq!(action, 1, "{what}: a scroll");
        scroll = back.tstates;
    }
    let figures = Figures {
        enter: enter.tstates,
        draw: draw.tstates,
        blit: blit.tstates,
        down: down.tstates,
        scroll,
        libs_key: libs_key.tstates,
        stack: (depth(&enter), depth(&draw), key_stack),
    };
    let first = figures.libs_key + figures.enter + figures.draw + figures.blit;
    println!(
        "{what} on {}: enter {} draw {} blit {} key {} scroll {} libs_key {} first frame {first} stack enter/draw/key {:?}",
        if real {
            "the reference OS"
        } else {
            "the stub OS"
        },
        figures.enter,
        figures.draw,
        figures.blit,
        figures.down,
        figures.scroll,
        figures.libs_key,
        figures.stack
    );
    let _ = Key::Up;
    figures
}

/// The stack of the enter, the draw and a key, the caller's return address counted, for each population: on the stub OS and on
/// the reference OS, where the OS's flash copy of an archived proof's variable adds 14 to the enter.
type Stacks = (u16, u16, u16);

const STACKS: [(&str, Stacks, Stacks); 5] = [
    ("0 proofs", (18, 22, 8), (18, 22, 8)),
    ("1 proof", (24, 30, 8), (24, 30, 8)),
    ("6 mixed proofs", (26, 30, 8), (40, 30, 8)),
    ("16 mixed proofs", (26, 30, 8), (40, 30, 8)),
    ("16 archived proofs", (26, 30, 8), (40, 30, 8)),
];

fn archived_all(n: usize) -> Vec<Plant> {
    mixed(n).into_iter().map(Plant::archived).collect()
}

fn costs(real: bool) {
    let mut worst = 0;
    let mut slowest_move = 0;
    for (name, plants) in [
        ("0 proofs", vec![]),
        ("1 proof", mixed(1)),
        ("6 mixed proofs", mixed(6)),
        ("16 mixed proofs", mixed(16)),
        ("16 archived proofs", archived_all(16)),
    ] {
        let f = measure(real, &plants, name);
        let (_, stub, reference) = STACKS
            .iter()
            .find(|row| row.0 == name)
            .expect("the population has a stack row");
        assert_eq!(
            f.stack,
            if real { *reference } else { *stub },
            "{name}: the stack of the enter, the draw and a key"
        );
        worst = worst.max(f.libs_key + f.enter + f.draw + f.blit);
        slowest_move = slowest_move.max(f.down).max(f.scroll);
    }
    println!("slowest first frame {worst}, slowest move {slowest_move}; 100 ms is {FIRST_FRAME}");
    assert!(worst < FIRST_FRAME_STOP, "past 300 ms");
    assert!(slowest_move < MOVE_STOP, "a move past 50 ms");
}

/// Libraries' enter with the live count, and the count's own call, which is what the enter gained.
fn libraries_enter(real: bool) {
    for (n, plants) in [(0, vec![]), (16, mixed(16))] {
        assert_eq!(plants.len(), n, "the population holds {n} proofs");
        let mut s = open(real, &plants);
        let stack_at = s.c.app.label("SCR_STACK");
        s.c.m().load_ram(stack_at, &[1, 0, 0]);
        let enter = stub(&mut s.c, "libs_enter", 0xA5, stack_at, false);
        let count = stub(&mut s.c, "far_ts_count", 0xA5, 0, false);
        println!(
            "Libraries' enter with {n} proofs on {}: {} T-states, of them the count {}; the figure before the count: {}",
            if real {
                "the reference OS"
            } else {
                "the stub OS"
            },
            enter.tstates,
            count.tstates,
            enter.tstates - count.tstates
        );
        assert!(count.tstates < 60_000, "the count costs 10 ms at most");
    }
}

#[test]
fn libraries_enter_with_the_count_on_the_stub_os() {
    libraries_enter(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn libraries_enter_with_the_count_on_the_reference_os() {
    libraries_enter(true);
}

#[test]
fn the_first_frame_and_a_move_fit_their_budgets_on_the_stub_os() {
    costs(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_first_frame_and_a_move_fit_their_budgets_on_the_reference_os() {
    costs(true);
}
