//! Use and Undo called through the entry page's stubs, as the shell calls them, on the stub OS and, ignored, on the
//! reference OS 2.43: the stack each exit uses, what each leaves of the machine, a step with no free RAM, and what
//! the step, its parts and Undo cost.

use crate::app::{Built, In, KERNEL_PAGE, around};
use crate::engine::SRC;
use crate::rig::*;
use crate::screen::*;
use crate::support::{pack_all, parse};
use crate::vars_rig::*;
use std::sync::OnceLock;

const TEXT_NOMATCH: u8 = 7;
const TEXT_BIG: u8 = 9;
const TEXT_UNDO: u8 = 6;

pub fn source() -> String {
    format!(
        "{SRC}\n${{ min $e |- ph $. maj $e |- ( ph -> ps ) $. ax-mp $a |- ps $. $}}\n\
         ${{ two.1 $e |- ph $. two.2 $e |- ( ph -> ps ) $. two $p |- ps $= wph wps two.1 two.2 ax-mp $. $}}\n"
    )
}

pub fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-step", &pack_all(&parse(&source()))))
}

/// The workspace's and the log's data addresses of the session on theorem `n`.
pub fn bases(c: &mut Caller, n: u16) -> (u16, u16) {
    let work = entry_of(c, "MCWORK").3 + 2;
    (work, entry_of(c, &format!("MP{n:04X}")).3 + 2)
}

pub fn engine(c: &mut Caller, entry: &str, a: u8, hl: u16, bc: u16, de: u16, ix: u16) -> Back {
    let input = In {
        a,
        hl,
        f: 0xFF,
        bc,
        de,
    };
    c.call(KERNEL_PAGE, entry, input, ix, false, true)
}

/// The app's frame for theorem `n` on a caller, entered, with the session open.
pub fn entered(real: bool, built: &'static Built, n: u16) -> (Caller, u16) {
    let mut c = caller_on(built, real);
    let at = put_frame(&mut c, n);
    assert_eq!(stub(&mut c, "try_enter_far", 0, at, false).status(), 0);
    assert_eq!(frame_bytes(&mut c, at)[..2], [KIND_TRY, 0]);
    (c, at)
}

/// A log as Trial::save writes it: the header's first 9 bytes, the theorem, the goal on screen and the steps.
pub fn log_of(header: &[u8], n: u16, goal: u8, steps: &[(u8, u16)]) -> Vec<u8> {
    let mut out = header[..9].to_vec();
    out.extend(n.to_le_bytes());
    out.push(goal);
    out.extend((steps.len() as u16).to_le_bytes());
    out.extend([0, 0]);
    for &(goal, word) in steps {
        out.push(goal);
        out.extend(word.to_le_bytes());
    }
    let sum = |b: &[u8]| b.iter().fold(0u16, |a, &x| a.wrapping_add(u16::from(x)));
    let check = sum(&out[..14]).wrapping_add(sum(&out[16..]));
    out[14..16].copy_from_slice(&check.to_le_bytes());
    out
}

/// The session of theorem `two` after ax-mp was applied to its goal, goal 2 on screen, as a replay leaves it.
pub fn after_the_apply(real: bool) -> (Caller, u16) {
    let n = number_in(&source(), "two");
    let ax_mp = number_in(&source(), "ax-mp");
    let (mut c, at) = entered(real, built(), n);
    let (work, log) = bases(&mut c, n);
    let header = c.m().read_ram(log, 16);
    let bytes = log_of(&header, n, 2, &[(0x80, ax_mp)]);
    c.m().load_ram(log, &bytes);
    let len = bytes.len() as u16;
    assert_eq!(engine(&mut c, "eg_open", 0, log, len, 0, work).status(), 0);
    assert_eq!(engine(&mut c, "eg_replay", 0, log, 0, 0, work).status(), 0);
    c.m().load_ram(at + 5, &[2]);
    (c, at)
}

fn a_step_with_no_bytes_free_succeeds_since_it_makes_no_call_to_the_os(real: bool) {
    let n = number_in(&source(), "idi");
    let mut c = caller_on(built(), real);
    leave_free(&mut c, NEW_NEEDS);
    let at = put_frame(&mut c, n);
    assert_eq!(stub(&mut c, "try_enter_far", 0, at, false).status(), 0);
    assert_eq!(free(&mut c), 1, "the open leaves the one byte it keeps");
    let fps = word(&mut c, FPS) + 1;
    c.m().load_ram(FPS, &fps.to_le_bytes());
    assert_eq!(free(&mut c), 0, "no byte is free");
    let before = snapshot(&mut c);
    assert_eq!(
        stub(&mut c, "try_key_far", KEY_F2, at, false).status(),
        REDRAW
    );
    assert_eq!(
        stub(&mut c, "try_key_far", KEY_ENTER, at, false).status(),
        REDRAW
    );
    let frame = frame_bytes(&mut c, at);
    assert_eq!(
        frame[5..7],
        [0xFF, 0],
        "the goal is closed, back to Candidates"
    );
    let after = snapshot(&mut c);
    assert_eq!(after.free, 0, "no OS call took or gave a byte");
    assert_eq!(after.vars.len(), before.vars.len());
    let log = after
        .vars
        .iter()
        .find(|v| v.name == format!("MP{n:04X}").as_bytes())
        .expect("the log");
    assert_eq!(log.data[12..14], [1, 0], "the step is in the AppVar");
    assert_eq!(
        log.data[16..19],
        [0x80, 0, 0x40],
        "as the group's first step, a close by hypothesis 0"
    );
}
twin!(
    no_ram_stub,
    no_ram_real,
    a_step_with_no_bytes_free_succeeds_since_it_makes_no_call_to_the_os
);

/// The stack each exit of Use and Undo uses, and the machine each leaves as it found it.
fn use_and_undo_use_the_stack_they_print_and_leave_the_machine(real: bool) {
    let one = number_in(&source(), "idi");
    let mut seen = Vec::new();
    for ei in [false, true] {
        let mut row = Vec::new();
        // Use that closes, then Undo by the copy, then Undo with nothing in the log.
        let (mut c, at) = entered(real, built(), one);
        let before = (c.m().in_port(5), c.m().in_port(0x20), c.m().in_port(7));
        stub(&mut c, "try_key_far", KEY_F2, at, ei);
        let used = stub(&mut c, "try_key_far", KEY_ENTER, at, ei);
        assert_eq!(used.status(), REDRAW, "Use");
        leaves_the_machine(&mut c, "Use", &used, ei, before);
        let undone = stub(&mut c, "try_key_far", KEY_F4, at, ei);
        assert_eq!(undone.status(), REDRAW, "Undo");
        assert_eq!(frame_bytes(&mut c, at)[5..9], [0, 0, 0, 0]);
        leaves_the_machine(&mut c, "Undo", &undone, ei, before);
        let (base, _) = bases(&mut c, one);
        let workspace = c.m().read_ram(base, 7670);
        let nothing = stub(&mut c, "try_key_far", KEY_F4, at, ei);
        assert_eq!(nothing.status(), PUSH, "Undo with nothing");
        assert_eq!(pushed(&mut c)[..3], [KIND_NOTICE, NOTICE_TRY, TEXT_UNDO]);
        assert_eq!(
            c.m().read_ram(base, 7670),
            workspace,
            "Undo with nothing makes no engine call"
        );
        leaves_the_machine(&mut c, "Undo with nothing", &nothing, ei, before);
        row.extend([depth(&used), depth(&undone), depth(&nothing)]);
        // A Use the engine refuses.
        let two = number_in(&source(), "two");
        let (mut c, at) = entered(real, built(), two);
        stub(&mut c, "try_key_far", KEY_F2, at, ei);
        let refused = stub(&mut c, "try_key_far", KEY_ENTER, at, ei);
        assert_eq!(refused.status(), PUSH, "a refusal");
        assert_eq!(pushed(&mut c)[..3], [KIND_NOTICE, NOTICE_TRY, TEXT_NOMATCH]);
        leaves_the_machine(&mut c, "a refused Use", &refused, ei, before);
        row.push(depth(&refused));
        // Use with a full log.
        let (mut c, at) = entered(real, built(), one);
        let (_, log) = bases(&mut c, one);
        c.m().load_ram(log + 12, &[96, 0]);
        stub(&mut c, "try_key_far", KEY_F2, at, ei);
        let full = stub(&mut c, "try_key_far", KEY_ENTER, at, ei);
        assert_eq!(full.status(), PUSH, "a full log");
        assert_eq!(pushed(&mut c)[..3], [KIND_NOTICE, NOTICE_TRY, TEXT_BIG]);
        leaves_the_machine(&mut c, "a full log", &full, ei, before);
        row.push(depth(&full));
        // Undo with no copy: eg_undo and the replay.
        let (mut c, at) = after_the_apply(real);
        let replayed = stub(&mut c, "try_key_far", KEY_F4, at, ei);
        assert_eq!(replayed.status(), REDRAW, "Undo by replay");
        assert_eq!(
            frame_bytes(&mut c, at)[5..9],
            [0, 0, 0, 0],
            "back to the first goal"
        );
        leaves_the_machine(&mut c, "Undo by replay", &replayed, ei, before);
        row.push(depth(&replayed));
        seen.push(row);
    }
    println!(
        "{}: stack of Use, Undo, Undo with nothing, a refusal, a full log, Undo by replay {seen:?}",
        os_name(real)
    );
    let want: [u16; 6] = if real { REAL_STACK } else { STUB_STACK };
    assert_eq!(seen[0], want, "the stack each exit uses, interrupts off");
    let frame = if real { 10 } else { STUB_HANDLER_FRAME };
    for (off, on) in seen[0].iter().zip(&seen[1]) {
        assert!(
            (*off..=*off + frame).contains(on),
            "an interrupt adds at most the handler's frame, {frame} bytes"
        );
    }
}
twin!(
    stack_stub,
    stack_real,
    use_and_undo_use_the_stack_they_print_and_leave_the_machine
);

const STUB_STACK: [u16; 6] = [26, 26, 26, 26, 26, 32];
const REAL_STACK: [u16; 6] = [40; 6];

fn what_a_step_its_parts_and_undo_cost(real: bool) {
    let one = number_in(&source(), "idi");
    let (mut c, _) = entered(real, built(), one);
    let (work, log) = bases(&mut c, one);
    let part =
        |c: &mut Caller, entry: &str, a: u8, hl: u16, de: u16| engine(c, entry, a, hl, 0, de, work);
    let save = part(&mut c, "eg_save", 0xA5, 0, 0);
    let close = part(&mut c, "eg_close", 0, 0, 0);
    let append = part(&mut c, "eg_log_append", 0x80, log, 0x4000);
    let following = part(&mut c, "eg_following", 0, 0, 0);
    let screen = part(&mut c, "eg_log_screen", 0xFF, log, 0);
    let both_calls = c.engine_calls(&following) + c.engine_calls(&screen);
    let (mut c, at2) = entered(real, built(), one);
    stub(&mut c, "try_key_far", KEY_F2, at2, false);
    let used = stub(&mut c, "try_key_far", KEY_ENTER, at2, false);
    assert_eq!(used.status(), REDRAW);
    let draw = stub(&mut c, "try_draw_far", 0, at2, false);
    let undone = stub(&mut c, "try_key_far", KEY_F4, at2, false);
    assert_eq!(undone.status(), REDRAW);
    stub(&mut c, "try_key_far", KEY_F2, at2, false);
    stub(&mut c, "try_key_far", KEY_ENTER, at2, false);
    let clear = stub(&mut c, "try_key_far", KEY_CLEAR, at2, false);
    assert_eq!(clear.status(), POP);
    let (mut c, at3) = entered(real, built(), one);
    stub(&mut c, "try_key_far", KEY_F2, at3, false);
    stub(&mut c, "try_key_far", KEY_ENTER, at3, false);
    let putaway = entry_call(&mut c, "far_ts_close", In::default());
    println!(
        "{}: Use {}, of it save {}, close {}, append {}, following {}, log screen {}; draw after Use {}; Undo {}; CLEAR with a step {}; putaway with a step {}",
        os_name(real),
        used.tstates,
        save.tstates,
        close.tstates,
        append.tstates,
        following.tstates,
        screen.tstates,
        draw.tstates,
        undone.tstates,
        clear.tstates,
        putaway.tstates
    );
    let want = if real { REAL_ACCOUNTS } else { STUB_ACCOUNTS };
    let got = [
        &used, &save, &close, &append, &draw, &undone, &clear, &putaway,
    ];
    let names = [
        "Use",
        "the save",
        "the close",
        "the append",
        "the draw after Use",
        "Undo",
        "CLEAR with a step",
        "the putaway with a step",
    ];
    for ((what, back), account) in names.into_iter().zip(got).zip(want) {
        account.holds(what, back.tstates, c.engine_calls(back));
    }
    let both = following.tstates + screen.tstates;
    FOLLOWING.holds("the following goal and the log screen", both, both_calls);
}
twin!(
    costs_use_stub,
    costs_use_real,
    what_a_step_its_parts_and_undo_cost
);

const FOLLOWING: Account = Account::new(1_300, 1_300, 0);
/// Main's figures for Use, the save, the close, the append, the draw after Use, Undo, CLEAR with a step and the putaway.
/// Use's `left` (455) holds the step's try flag (37), the shared tail (95) and the landing's two cursor bytes (44) that the
/// commits that added them measured, and 279 not accounted for; the draw after Use has 51 not accounted for. Undo's window
/// is a landing: ARITY_COPY is its term and 7,548 is the landing's resolve of the goal's key, lib_pack and the block's reset
/// (7,543 in the enter of screen.rs) and 5 more, not split.
/// What the finish adds to a Use that ends a proof with no unknown to bind: eg_finish's setup and recheck and the second
/// log screen write, less the crossings of the two calls.
const FINISH_NOTHING_TO_BIND: i32 = 6_826 - 2 * CROSSING as i32;
const STUB_ACCOUNTS: [Account; 8] = [
    Account::new(96_168, 104_846, 8)
        .moved(TREE_ENTER)
        .moved(FINISH_NOTHING_TO_BIND)
        .left(455),
    Account::new(80_505, 80_505, 0),
    Account::new(4_996, 4_996, 0),
    Account::new(665, 665, 0),
    Account::new(106_915, 107_702, 3)
        .moved(TREE_DRAW)
        .moved(SHORTER_COPY)
        .left(130),
    Account::new(89_834, 101_684, 4)
        .moved(ARITY_COPY)
        .moved(TREE_UNDO + TREE_LAND)
        .left(7_566),
    Account::new(22_081, 22_105, 0).moved(TREE_CLEAR),
    Account::new(21_842, 21_842, 0),
];
const REAL_ACCOUNTS: [Account; 8] = [
    Account::new(102_052, 110_730, 8)
        .moved(TREE_ENTER)
        .moved(FINISH_NOTHING_TO_BIND)
        .left(455),
    Account::new(80_505, 80_505, 0),
    Account::new(4_996, 4_996, 0),
    Account::new(665, 665, 0),
    Account::new(112_799, 113_586, 3)
        .moved(TREE_DRAW)
        .moved(SHORTER_COPY)
        .left(130),
    Account::new(95_718, 107_568, 4)
        .moved(ARITY_COPY)
        .moved(TREE_UNDO + TREE_LAND)
        .left(7_566),
    Account::new(85_040, 85_064, 0).moved(TREE_CLEAR),
    Account::new(84_801, 84_801, 0),
];
