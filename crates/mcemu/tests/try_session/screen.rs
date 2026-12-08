//! The proving screen's enter, draw and key called through the entry page's stubs, as the shell calls
//! them, on the stub OS and, ignored, on the reference OS 2.43: what each leaves of the machine, the
//! stack it uses, the variables it makes and gives back, and what it costs.

use crate::app::{Built, DATA_PAGE, In, TRY_PAGE, around};
use crate::engine::{SRC, fixture, with_model};
use crate::realos::BASE;
use crate::rig::*;
use crate::support::{pack_all, parse};
use crate::vars_rig::*;
use std::sync::OnceLock;

pub const KIND_TRY: u8 = 11;
pub const KIND_NOTICE: u8 = 2;
pub const NOTICE_TRY: u8 = 9;
pub const KEY_CLEAR: u8 = 6;
pub const KEY_UP: u8 = 1;
pub const KEY_DOWN: u8 = 2;
pub const KEY_ENTER: u8 = 5;
pub const KEY_F1: u8 = 7;
pub const KEY_F2: u8 = 8;
pub const KEY_F3: u8 = 9;
pub const KEY_F4: u8 = 10;
pub const KEY_F5: u8 = 11;
pub const REDRAW: u8 = 1;
pub const PUSH: u8 = 2;
pub const POP: u8 = 3;
const AXIOM: u8 = 0;
const LARGE: u8 = 1;
const SYNTAX: u8 = 2;
const MEMORY: u8 = 3;
const DAMAGED: u8 = 4;

fn syntax_source() -> String {
    format!("{SRC}\nwid $p wff ( ph -> ph ) $= wph wph wi $.\n")
}

fn syntax_fixture() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-syntax", &pack_all(&parse(&syntax_source()))))
}

pub fn caller_on(built: &'static Built, real: bool) -> Caller {
    if real {
        Caller::on_real_os(built)
    } else {
        Caller::boot(built)
    }
}

pub fn number_of(label: &str) -> u16 {
    with_model(SRC, "idi", |m| m.mirror.number(label) as u16)
}

pub fn number_in(src: &str, label: &str) -> u16 {
    with_model(src, "idi", |m| m.mirror.number(label) as u16)
}

pub fn frame_at(c: &mut Caller) -> u16 {
    c.app.label("SCR_STACK") + 16
}

/// The frame the theorem screen's Try pushes for assertion `n`, written at the second frame of the stack.
pub fn put_frame(c: &mut Caller, n: u16) -> u16 {
    let at = frame_at(c);
    let mut b = vec![KIND_TRY, 0];
    b.extend(n.to_le_bytes());
    b.resize(16, 0);
    c.m().load_ram(at, &b);
    let large = c.app.label("TV_LARGE");
    c.m().load_ram(large, &[0]);
    at
}

pub fn stub(c: &mut Caller, label: &str, a: u8, hl: u16, ei: bool) -> Back {
    let input = In {
        a,
        hl,
        f: 0xFF,
        bc: 0x1234,
        de: 0x5678,
    };
    c.call(BASE, label, input, 0x1111, ei, true)
}

/// The bytes below the stack's top the call wrote, the caller's return address counted.
pub fn depth(back: &Back) -> u16 {
    let low = STACK_TOP - STACK_ROOM;
    let lowest = back
        .writes
        .iter()
        .map(|w| w.addr)
        .filter(|a| (low..STACK_TOP).contains(a))
        .min()
        .expect("the call used the stack");
    STACK_TOP - lowest
}

pub fn frame_bytes(c: &mut Caller, at: u16) -> Vec<u8> {
    c.m().read_ram(at, 16)
}

fn names(c: &mut Caller) -> Vec<Vec<u8>> {
    snapshot(c)
        .vars
        .into_iter()
        .filter(|v| v.ty == APPVAR)
        .map(|v| v.name)
        .collect()
}

pub fn leaves_the_machine(c: &mut Caller, what: &str, back: &Back, ei: bool, before: (u8, u8, u8)) {
    assert_eq!(back.regs.iff1 != 0, ei, "{what}: interrupts");
    assert_eq!(back.ports.0, before.0, "{what}: port 5");
    assert_eq!(back.ports.1, BASE, "{what}: the entry page is mapped");
    assert_eq!(back.ports.2, before.2, "{what}: port 7");
    assert_eq!(c.m().in_port(0x20), before.1, "{what}: the speed");
}

fn the_enter_the_draw_and_the_key_leave_the_machine_as_they_found_it(real: bool) {
    let n = number_of("idi");
    let mut seen = Vec::new();
    for ei in [false, true] {
        let mut c = caller_on(fixture(), real);
        let at = put_frame(&mut c, n);
        let before = (c.m().in_port(5), c.m().in_port(0x20), c.m().in_port(7));
        let enter = stub(&mut c, "try_enter_far", 0xA5, at, ei);
        assert_eq!(enter.status(), 0, "the enter");
        leaves_the_machine(&mut c, "enter", &enter, ei, before);
        let frame = frame_bytes(&mut c, at);
        assert_eq!(frame[..6], [KIND_TRY, 0, n as u8, (n >> 8) as u8, 1, 0]);
        let draw = stub(&mut c, "try_draw_far", 0xA5, at, ei);
        leaves_the_machine(&mut c, "draw", &draw, ei, before);
        let mut drawn = frame.clone();
        drawn[9] = 1;
        assert_eq!(
            frame_bytes(&mut c, at),
            drawn,
            "a draw leaves the frame but for the goal's rows"
        );
        let key = stub(&mut c, "try_key_far", KEY_UP, at, ei);
        assert_eq!(key.status(), 0, "UP stays");
        leaves_the_machine(&mut c, "key", &key, ei, before);
        let clear = stub(&mut c, "try_key_far", KEY_CLEAR, at, ei);
        assert_eq!(clear.status(), POP, "CLEAR pops");
        leaves_the_machine(&mut c, "clear", &clear, ei, before);
        seen.push((depth(&enter), depth(&draw), depth(&key), depth(&clear)));
    }
    println!(
        "{}: stack of enter, draw, key, CLEAR {seen:?}",
        os_name(real)
    );
    if real {
        let (frame, taken) = caller_on(fixture(), true).interrupt_frame();
        println!(
            "the reference OS's interrupt handler: {frame} bytes of stack, {taken} interrupts taken"
        );
        assert_eq!(taken, 64, "every wait ends by an interrupt");
        let (off, on) = (seen[0], seen[1]);
        assert_eq!(
            off,
            (42, 42, 42, 38),
            "interrupts off, the OS's own calls included"
        );
        for (low, high) in [(off.0, on.0), (off.1, on.1), (off.2, on.2), (off.3, on.3)] {
            assert!(
                (low..=low + frame).contains(&high),
                "{low} with interrupts off, {high} on, the handler's frame {frame}"
            );
        }
    } else {
        assert_eq!(seen[0], (28, 30, 28, 24), "the header's figures");
        let (off, on) = (seen[0], seen[1]);
        for (low, high) in [(off.0, on.0), (off.1, on.1), (off.2, on.2), (off.3, on.3)] {
            assert!(
                (low..=low + STUB_HANDLER_FRAME).contains(&high),
                "an interrupt adds at most the handler's frame"
            );
        }
    }
}
twin!(
    exits_stub,
    exits_real,
    the_enter_the_draw_and_the_key_leave_the_machine_as_they_found_it
);

fn a_fresh_proof_makes_the_workspace_and_the_log_and_clear_gives_them_back(real: bool) {
    let n = number_of("idi");
    let mut c = caller_on(fixture(), real);
    let at = put_frame(&mut c, n);
    let before = snapshot(&mut c);
    assert_eq!(stub(&mut c, "try_enter_far", 0, at, false).status(), 0);
    let log = format!("MP{n:04X}").into_bytes();
    assert_eq!(names(&mut c), [b"MCWORK".to_vec(), log], "both are made");
    assert_eq!(frame_bytes(&mut c, at)[4], 1);
    assert_eq!(
        stub(&mut c, "try_key_far", KEY_CLEAR, at, false).status(),
        POP
    );
    assert_eq!(
        snapshot(&mut c),
        before,
        "CLEAR leaves no variable and the same free RAM"
    );
}
twin!(
    clear_stub,
    clear_real,
    a_fresh_proof_makes_the_workspace_and_the_log_and_clear_gives_them_back
);

fn a_refusal_writes_the_notice_over_the_frame_and_makes_nothing(real: bool) {
    let cases = [
        (fixture(), number_of("ax-1"), AXIOM, "an axiom"),
        (
            syntax_fixture(),
            number_in(&syntax_source(), "wid"),
            SYNTAX,
            "a syntax statement",
        ),
    ];
    for (built, n, text, what) in cases {
        let mut c = caller_on(built, real);
        let at = put_frame(&mut c, n);
        let before = snapshot(&mut c);
        assert_eq!(stub(&mut c, "try_enter_far", 0, at, false).status(), 0);
        let frame = frame_bytes(&mut c, at);
        assert_eq!(frame[..3], [KIND_NOTICE, NOTICE_TRY, text], "{what}");
        assert_eq!(snapshot(&mut c), before, "{what}: nothing is made");
    }
}
twin!(
    refusals_stub,
    refusals_real,
    a_refusal_writes_the_notice_over_the_frame_and_makes_nothing
);

fn a_statement_the_theorem_screen_did_not_lay_out_is_refused_as_too_large(real: bool) {
    let n = number_of("idi");
    let mut c = caller_on(fixture(), real);
    let at = put_frame(&mut c, n);
    let large = c.app.label("TV_LARGE");
    c.m().load_ram(large, &[1]);
    let before = snapshot(&mut c);
    assert_eq!(stub(&mut c, "try_enter_far", 0, at, false).status(), 0);
    assert_eq!(
        frame_bytes(&mut c, at)[..3],
        [KIND_NOTICE, NOTICE_TRY, LARGE]
    );
    assert_eq!(snapshot(&mut c), before, "nothing is made");
}
twin!(
    large_stub,
    large_real,
    a_statement_the_theorem_screen_did_not_lay_out_is_refused_as_too_large
);

fn many_hypotheses_source() -> String {
    let hyps: String = (1..=40)
        .map(|i| format!("  big.{i} $e |- ph $.\n"))
        .collect();
    format!("{SRC}\n${{\n{hyps}  big $p |- ph $= big.1 $.\n$}}\n")
}

fn many_hypotheses_fixture() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-hyps", &pack_all(&parse(&many_hypotheses_source()))))
}

fn an_engine_refusal_after_the_open_closes_the_session(real: bool) {
    let n = number_in(&many_hypotheses_source(), "big");
    let mut c = caller_on(many_hypotheses_fixture(), real);
    let at = put_frame(&mut c, n);
    let before = snapshot(&mut c);
    assert_eq!(stub(&mut c, "try_enter_far", 0, at, false).status(), 0);
    assert_eq!(
        frame_bytes(&mut c, at)[..3],
        [KIND_NOTICE, NOTICE_TRY, SYNTAX]
    );
    assert!(
        !names(&mut c).contains(&b"MCWORK".to_vec()),
        "the workspace is deleted"
    );
    assert_eq!(
        snapshot(&mut c),
        before,
        "no workspace and no log is left, and the free RAM is as before"
    );
}
twin!(
    engine_refusal_stub,
    engine_refusal_real,
    an_engine_refusal_after_the_open_closes_the_session
);

fn short_ram_is_refused_one_byte_under_the_need_and_opens_at_it(real: bool) {
    let n = number_of("idi");
    for (free_bytes, ok) in [(NEW_NEEDS - 1, false), (NEW_NEEDS, true)] {
        let mut c = caller_on(fixture(), real);
        leave_free(&mut c, free_bytes);
        let at = put_frame(&mut c, n);
        let before = snapshot(&mut c);
        assert_eq!(stub(&mut c, "try_enter_far", 0, at, false).status(), 0);
        let frame = frame_bytes(&mut c, at);
        if ok {
            assert_eq!(frame[..5], [KIND_TRY, 0, n as u8, (n >> 8) as u8, 1]);
        } else {
            assert_eq!(frame[..3], [KIND_NOTICE, NOTICE_TRY, MEMORY]);
            assert_eq!(snapshot(&mut c), before, "nothing is made");
        }
    }
}
twin!(
    memory_stub,
    memory_real,
    short_ram_is_refused_one_byte_under_the_need_and_opens_at_it
);

fn a_saved_log_is_treated_as_damaged_and_left_as_it_was(real: bool) {
    let n = number_of("idi");
    let mut c = caller_on(fixture(), real);
    make(&mut c, &format!("MP{n:04X}"), 22, 0);
    let log_at = entry_of(&mut c, &format!("MP{n:04X}")).3;
    c.m().load_ram(log_at + 2, &log_bytes(22, 2));
    let at = put_frame(&mut c, n);
    let before = snapshot(&mut c);
    assert_eq!(stub(&mut c, "try_enter_far", 0, at, false).status(), 0);
    assert_eq!(
        frame_bytes(&mut c, at)[..3],
        [KIND_NOTICE, NOTICE_TRY, DAMAGED]
    );
    assert_eq!(
        snapshot(&mut c),
        before,
        "the log is as it was and no workspace is left"
    );
}
twin!(
    saved_stub,
    saved_real,
    a_saved_log_is_treated_as_damaged_and_left_as_it_was
);

fn the_enter_the_draw_and_their_parts_cost_what_they_print(real: bool) {
    let n = number_of("idi");
    let mut c = caller_on(fixture(), real);
    let at = put_frame(&mut c, n);
    let enter = stub(&mut c, "try_enter_far", 0, at, false);
    let draw = stub(&mut c, "try_draw_far", 0, at, false);
    let mut part = |page: u8, label: &str| {
        let input = In {
            a: 0xA5,
            f: 0xFF,
            bc: 0x1234,
            de: 0x5678,
            hl: at,
        };
        c.call(page, label, input, 0x1111, false, true)
    };
    let (facts, tokens, put) = (
        part(TRY_PAGE, "try_facts"),
        part(DATA_PAGE, "try_tokens"),
        part(TRY_PAGE, "try_put"),
    );
    let clear = stub(&mut c, "try_key_far", KEY_CLEAR, at, false);
    println!(
        "{}: enter {}, draw {}, of it facts {}, tokens {}, fm {}; CLEAR {}",
        os_name(real),
        enter.tstates,
        draw.tstates,
        facts.tstates,
        tokens.tstates,
        put.tstates,
        clear.tstates
    );
    let want = if real { REAL_ACCOUNTS } else { STUB_ACCOUNTS };
    let got = [&enter, &draw, &facts, &tokens, &put, &clear];
    for ((what, back), account) in ["enter", "draw", "facts", "tokens", "fm", "CLEAR"]
        .into_iter()
        .zip(got)
        .zip(want)
    {
        account.holds(what, back.tstates, c.engine_calls(back));
    }
}

/// What ts_count's walk, now split into calls with a name test of four hex digits, spends over main's on the table of an
/// enter with no proof: vars.rs's count at no proof less main's, on each OS.
const STUB_COUNT_WALK: i32 = (STUB_COUNT_EMPTY - STUB_COUNT_MAIN) as i32;
const REAL_COUNT_WALK: i32 = (REAL_COUNT_EMPTY - REAL_COUNT_MAIN) as i32;
/// Main's figures. The enter holds a landing: the stub OS's fill of MCWORK, eg_start's flag, the write of ts_lib and the
/// arity copy are the terms, and 7,543 more is the landing's resolve of the goal's key, lib_pack on the fixture and the block's reset, not split.
/// The draw, facts, tokens and fm figures differ from main's by what `left` states: tokens and fm are 729 and 1,330
/// fewer where the builder runs on the data page, facts is 1,391 more, the draw of the fixture's goal is dearer by 7,035
/// on the stub and 12,919 on the reference OS; none of the four is measured apart.
const STUB_ACCOUNTS: [Account; 6] = [
    Account::new(268_214, 301_696, 5)
        .moved(MCWORK_FILL)
        .moved(STUB_COUNT_WALK)
        .moved(TRY_FLAG_START)
        .moved(TRY_LIB)
        .moved(ARITY_COPY)
        .left(7_609),
    Account::new(108_625, 111_819, 4)
        .moved(TREE_DRAW)
        .moved(SHORTER_COPY + BLANK_THIRD_KEY)
        .left(7_035),
    Account::new(3_023, 5_406, 4).left(1_391),
    Account::new(3_685, 2_956, 0).left(-729),
    Account::new(16_423, 15_093, 0).left(-1_330),
    Account::new(25_722, 25_746, 0).moved(TREE_CLEAR),
];
const REAL_ACCOUNTS: [Account; 6] = [
    Account::new(157_084, 170_646, 5)
        .moved(REAL_COUNT_WALK)
        .moved(TRY_FLAG_START)
        .moved(TRY_LIB)
        .moved(ARITY_COPY)
        .left(7_609),
    Account::new(114_509, 123_587, 4)
        .moved(TREE_DRAW)
        .moved(SHORTER_COPY + BLANK_THIRD_KEY)
        .left(12_919),
    Account::new(3_023, 5_406, 4).left(1_391),
    Account::new(3_685, 2_956, 0).left(-729),
    Account::new(16_423, 15_093, 0).left(-1_330),
    Account::new(92_180, 92_204, 0).moved(TREE_CLEAR),
];
twin!(
    costs_stub,
    costs_real,
    the_enter_the_draw_and_their_parts_cost_what_they_print
);

/// The notice a key pushed, from the frame the framework is to push.
pub fn pushed(c: &mut Caller) -> Vec<u8> {
    let at = c.app.label("scr_new");
    c.m().read_ram(at, 16)
}

fn the_hyps_view_and_the_notice_keys_leave_the_machine_and_use_the_stack_they_print(real: bool) {
    let n = number_of("idi");
    let mut seen = Vec::new();
    for ei in [false, true] {
        let mut c = caller_on(fixture(), real);
        let at = put_frame(&mut c, n);
        let before = (c.m().in_port(5), c.m().in_port(0x20), c.m().in_port(7));
        assert_eq!(stub(&mut c, "try_enter_far", 0xA5, at, ei).status(), 0);
        let view = stub(&mut c, "try_key_far", KEY_F2, at, ei);
        assert_eq!(view.status(), REDRAW, "F2 switches the view");
        leaves_the_machine(&mut c, "F2", &view, ei, before);
        assert_eq!(frame_bytes(&mut c, at)[6], 1, "the view");
        let draw = stub(&mut c, "try_draw_far", 0xA5, at, ei);
        leaves_the_machine(&mut c, "the Hyps draw", &draw, ei, before);
        let frame = frame_bytes(&mut c, at);
        assert_eq!(
            frame[6..10],
            [1, 0, 0, 1],
            "the view, cursor, top and the goal's rows"
        );
        let down = stub(&mut c, "try_key_far", KEY_DOWN, at, ei);
        assert_eq!(down.status(), 0, "one hypothesis: Down stays");
        leaves_the_machine(&mut c, "Down", &down, ei, before);
        assert_eq!(
            frame_bytes(&mut c, at),
            frame,
            "Down at the last hypothesis"
        );
        let zoom = stub(&mut c, "try_key_far", KEY_F3, at, ei);
        assert_eq!(zoom.status(), 0, "F3 stays in the Hyps view");
        leaves_the_machine(&mut c, "F3", &zoom, ei, before);
        assert_eq!(frame_bytes(&mut c, at), frame, "F3 changes nothing");
        let back = stub(&mut c, "try_key_far", KEY_CLEAR, at, ei);
        assert_eq!(back.status(), REDRAW, "CLEAR in the Hyps view");
        leaves_the_machine(&mut c, "CLEAR in Hyps", &back, ei, before);
        assert_eq!(frame_bytes(&mut c, at)[6], 0, "back to Candidates");
        let candidates = frame_bytes(&mut c, at);
        let zoom_cands = stub(&mut c, "try_key_far", KEY_F3, at, ei);
        assert_eq!(zoom_cands.status(), 0, "F3 stays in the Candidates view");
        leaves_the_machine(&mut c, "F3 in Candidates", &zoom_cands, ei, before);
        assert_eq!(frame_bytes(&mut c, at), candidates, "F3 changes nothing");
        for (key, text, what) in [
            (KEY_ENTER, 5, "Enter"),
            (KEY_F1, 5, "F1"),
            (KEY_F4, 6, "F4"),
        ] {
            let pushes = stub(&mut c, "try_key_far", key, at, ei);
            assert_eq!(pushes.status(), PUSH, "{what}");
            assert_eq!(
                pushed(&mut c)[..3],
                [KIND_NOTICE, NOTICE_TRY, text],
                "{what}"
            );
            leaves_the_machine(&mut c, what, &pushes, ei, before);
        }
        seen.push((
            depth(&view),
            depth(&draw),
            depth(&down),
            depth(&zoom),
            depth(&back),
        ));
    }
    println!(
        "{}: stack of F2, the Hyps draw, Down, F3, CLEAR in Hyps {seen:?}",
        os_name(real)
    );
    if real {
        assert_eq!(seen, [(8, 46, 42, 8, 8), (8, 46, 42, 8, 8)]);
    } else {
        assert_eq!(seen[0], (8, 32, 28, 8, 8));
        let (off, on) = (seen[0], seen[1]);
        for (low, high) in [
            (off.0, on.0),
            (off.1, on.1),
            (off.2, on.2),
            (off.3, on.3),
            (off.4, on.4),
        ] {
            assert!(
                (low..=low + 2).contains(&high),
                "{low} with interrupts off, {high} on, the stub's handler frame 2"
            );
        }
    }
}
twin!(
    hyps_stub,
    hyps_real,
    the_hyps_view_and_the_notice_keys_leave_the_machine_and_use_the_stack_they_print
);

pub const KEY_LEFT: u8 = 3;
pub const KEY_RIGHT: u8 = 4;

pub fn ten_source() -> String {
    let mut src = format!("{SRC}\n${{\n");
    for i in 0..10 {
        src += &format!("ten.{i} $e |- ph $.\n");
    }
    src + "ten $p |- ph $= ten.0 $. $}\n"
}

pub fn ten_fixture() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-ten", &pack_all(&parse(&ten_source()))))
}

/// The keys that move the cursor in a page of 4, from the first of ten hypotheses, with the scr_patch each stores
/// (the header's rules: inside the page the old row in it plus 1, a scroll 80h with 40h for rows moving down, the
/// number of rows times 10h and the row the old cursor is left in plus 1 or 0, a page or more 5) and where the
/// cursor and the first shown are after it.
pub const MOVES: [(u8, u8, u8, u8); 11] = [
    (KEY_DOWN, 0x01, 1, 0),
    (KEY_DOWN, 0x02, 2, 0),
    (KEY_DOWN, 0x03, 3, 0),
    (KEY_DOWN, 0x93, 4, 1),
    (KEY_UP, 0x04, 3, 1),
    (KEY_UP, 0x03, 2, 1),
    (KEY_UP, 0x02, 1, 1),
    (KEY_UP, 0xD2, 0, 0),
    (KEY_RIGHT, 0x90, 4, 1),
    (KEY_RIGHT, 0x05, 8, 5),
    (KEY_LEFT, 0xD0, 4, 4),
];

fn the_partial_draws_and_the_keys_that_ask_for_them_leave_the_machine_and_use_the_stack_they_print(
    real: bool,
) {
    let n = number_in(&ten_source(), "ten");
    let mut seen = Vec::new();
    for ei in [false, true] {
        let mut c = caller_on(ten_fixture(), real);
        let at = put_frame(&mut c, n);
        let before = (c.m().in_port(5), c.m().in_port(0x20), c.m().in_port(7));
        assert_eq!(stub(&mut c, "try_enter_far", 0xA5, at, ei).status(), 0);
        assert_eq!(stub(&mut c, "try_key_far", KEY_F2, at, ei).status(), REDRAW);
        let full = stub(&mut c, "try_draw_far", 0xA5, at, ei);
        leaves_the_machine(&mut c, "the full draw", &full, ei, before);
        let patch = c.app.label("scr_patch");
        let stays = stub(&mut c, "try_key_far", KEY_UP, at, ei);
        assert_eq!(stays.status(), 0, "Up at the first stays");
        assert_eq!(c.m().read_ram(patch, 1), [0], "and stores no patch");
        let mut depths = vec![(depth(&full), depth(&stays))];
        for (key, want, cursor, top) in MOVES {
            let what = format!("key {key} to {cursor}");
            let moved = stub(&mut c, "try_key_far", key, at, ei);
            assert_eq!(moved.status(), REDRAW, "{what}");
            leaves_the_machine(&mut c, &what, &moved, ei, before);
            assert_eq!(c.m().read_ram(patch, 1), [want], "{what}: scr_patch");
            assert_eq!(frame_bytes(&mut c, at)[7..9], [cursor, top], "{what}");
            let drawn = stub(&mut c, "try_draw_far", 0xA5, at, ei);
            leaves_the_machine(
                &mut c,
                &format!("the draw after {what}"),
                &drawn,
                ei,
                before,
            );
            assert_eq!(
                c.m().read_ram(patch, 1),
                [want],
                "{what}: the draw keeps scr_patch"
            );
            depths.push((depth(&moved), depth(&drawn)));
        }
        seen.push(depths);
    }
    println!(
        "{}: stack of the full draw and the key that stays, then of each move's key and draw: {seen:?}",
        os_name(real)
    );
    let (off, on) = (&seen[0], &seen[1]);
    let slack = if real {
        caller_on(ten_fixture(), true).interrupt_frame().0
    } else {
        STUB_HANDLER_FRAME
    };
    for (a, b) in off.iter().zip(on) {
        for (low, high) in [(a.0, b.0), (a.1, b.1)] {
            assert!(
                (low..=low + slack).contains(&high),
                "{low} with interrupts off, {high} on, the handler's frame {slack}"
            );
        }
    }
    let (full, key, scroll) = if real { (46, 42, 46) } else { (32, 28, 32) };
    assert_eq!(off[0], (full, key), "the full draw and the key that stays");
    for (&(moving, draw), (_, want, ..)) in off.iter().skip(1).zip(MOVES) {
        assert_eq!(moving, key, "every moving key reaches the stay's depth");
        let inside = want < 5;
        assert_eq!(
            draw,
            if inside { 16 } else { scroll },
            "the draw for scr_patch {want:02X}"
        );
    }
}
twin!(
    partial_stub,
    partial_real,
    the_partial_draws_and_the_keys_that_ask_for_them_leave_the_machine_and_use_the_stack_they_print
);
