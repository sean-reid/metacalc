//! The count stops at 255 on both OSes: ts_count, ts_list, the rows of My proofs and Libraries, and the limit of 16 for a new
//! proof, with 255, 256 and 257 variables named for proofs. Each variable is 16 bytes, 31 with its entry, so 257 take 7,967
//! bytes of RAM.

use crate::list_rig::{Plant, THEOREMS, agrees};
use crate::myp_rig::{self, Screen};
use crate::rig::*;
use crate::screen::{caller_on, frame_bytes, number_of, put_frame, stub};
use crate::vars_rig::*;
use mcui::canvas::Call;
use mcui::{State, Ui};

fn count(c: &mut Caller) -> u8 {
    session_call(c, "ts_count", 0xA5, 0).status()
}

fn proof_names(c: &mut Caller) -> usize {
    entries(c)
        .iter()
        .filter(|e| e.1 == APPVAR && e.2.len() == 6 && e.2.starts_with(b"MP"))
        .count()
}

/// The figure of try_walk.inc's header, in T-states on the reference OS at 6 MHz.
const COUNT_255: u32 = 265_872;

fn the_count_of_ts_count_stops_at_255(real: bool) {
    let mut c = caller(real);
    let mut seen = Vec::new();
    for n in 1..=257usize {
        make(&mut c, &format!("MP{:04X}", n - 1), 16, 0);
        if [15, 16, 254, 255, 256, 257].contains(&n) {
            assert_eq!(proof_names(&mut c), n, "{n} variables are held");
            let back = session_call(&mut c, "ts_count", 0xA5, 0);
            let got = usize::from(back.status());
            assert_eq!(got, n.min(255), "the count of {n}");
            if real && n == 255 {
                pinned("ts_count at 255 proofs", back.tstates, COUNT_255);
            }
            seen.push((n, got, free(&mut c)));
        }
    }
    assert_eq!(seen.len(), 6, "every size was counted");
    assert_eq!(256usize as u8, 0, "a count in 8 bits wraps to 0 at 256");
    println!(
        "{}: (variables, counted, free bytes) {seen:?}",
        os_name(real)
    );
}

twin!(
    the_count_stops_at_255_on_the_stub,
    on_the_reference_os_the_count_stops_at_255,
    the_count_of_ts_count_stops_at_255
);

/// 45 sound proofs of the library's theorems and then variables that are not proofs, `n` in all.
fn held(n: usize) -> Vec<Plant> {
    let mut plants: Vec<Plant> = (1..=THEOREMS)
        .map(|k| crate::list_rig::sound(k, 1))
        .collect();
    plants.extend((0..n - THEOREMS).map(|i| Plant::new(0x1000 + i as u16, vec![9; 16])));
    plants
}

fn ts_list_counts_255_and_lists_what_the_model_lists(real: bool) {
    for n in [255, 256, 257] {
        let mut c = crate::list_rig::machine(real);
        let got = agrees(&mut c, real, &held(n));
        assert_eq!(usize::from(got.found), 255, "{n}: the count");
        assert_eq!(got.rows.len(), 32, "{n}: the rows");
    }
}

twin!(
    ts_list_counts_255_on_the_stub,
    on_the_reference_os_ts_list_counts_255,
    ts_list_counts_255_and_lists_what_the_model_lists
);

/// The plants of My proofs' library: 40 sound proofs and the rest not proofs.
fn mine(n: usize) -> Vec<Plant> {
    let mut plants: Vec<Plant> = (1..=myp_rig::SHORT)
        .map(|k| myp_rig::sound(k, 1, false))
        .collect();
    plants.extend((0..n - myp_rig::SHORT).map(|i| myp_rig::foreign(0x1000 + i as u16)));
    plants
}

fn the_list_and_libraries_show_255(real: bool) {
    for n in [255, 256, 257] {
        let plants = mine(n);
        let mut s: Screen = myp_rig::open(real, &plants);
        s.enter();
        let State::MyProofs { count, rows, .. } = s.ui.state() else {
            panic!("{n}: the model is on its list")
        };
        assert_eq!((count, rows), (255, 32), "{n}: the model's list");
        let table = s.c.app.label("MP_COUNT");
        assert_eq!(
            s.c.m().read_ram(table, 1),
            [255],
            "{n}: the count the screen holds"
        );
        s.same_frame(&format!("{n} variables, the list"));

        let stack_at = s.c.app.label("SCR_STACK");
        s.c.m().load_ram(stack_at, &[1, 0, 0]);
        stub(&mut s.c, "libs_enter", 0xA5, stack_at, false);
        let proofs = s.c.app.label("LIBS_PROOFS");
        assert_eq!(s.c.m().read_ram(proofs, 1), [255], "{n}: Libraries' count");
        let raw = s.c.app.label("LIBS_RAW");
        s.c.m().load_ram(stack_at, &[1, 0, 0]);
        stub(&mut s.c, "libs_draw", 0x55, stack_at, false);
        let zero = s.c.app.label("UI_FONT_CH_30") as u8;
        let want: Vec<u8> = [zero + 2, zero + 5, zero + 5, 0].to_vec();
        assert_eq!(s.c.m().read_ram(raw, 4), want, "{n}: the row's text");
        assert_eq!(
            libraries_row(&myp_rig::libraries(&plants)),
            "255",
            "{n}: the model's row"
        );
    }
}

fn libraries_row(ui: &Ui) -> String {
    ui.frame_calls()
        .1
        .into_iter()
        .find_map(|call| match call {
            Call::ListRow { left, right, .. } if left == "My proofs" => Some(right),
            _ => None,
        })
        .expect("the My proofs row is drawn")
}

twin!(
    the_list_and_libraries_show_255_on_the_stub,
    on_the_reference_os_the_list_and_libraries_show_255,
    the_list_and_libraries_show_255
);

/// Try on a theorem with no saved proof, with `n` variables held that are none of its: the frame's open byte and goal byte.
fn try_with(real: bool, n: usize) -> (u8, u8) {
    let mut c = caller_on(crate::engine::fixture(), real);
    let theorem = number_of("idi");
    for i in 0..n {
        make(&mut c, &format!("MP{:04X}", 0x1000 + i), 16, 0);
    }
    assert_ne!(0x1000 + n, usize::from(theorem), "none of them is its own");
    assert!(
        entries(&mut c)
            .iter()
            .all(|e| e.2 != format!("MP{theorem:04X}").into_bytes()),
        "the theorem has no saved proof"
    );
    let at = put_frame(&mut c, theorem);
    assert_eq!(stub(&mut c, "try_enter_far", 0, at, false).status(), 0);
    let frame = frame_bytes(&mut c, at);
    (frame[4], frame[5])
}

fn try_answers_the_sixteen_proofs_notice_from_16_variables_up_to_257(real: bool) {
    let probe = caller_on(crate::engine::fixture(), real);
    let (notice, full) = (
        probe.app.label("TYF_NOTICE") as u8,
        probe.app.label("TYT_FULL") as u8,
    );
    for n in [0, 15, 16, 17, 254, 255, 256, 257] {
        let (open, text) = try_with(real, n);
        if n >= 16 {
            assert_eq!((open, text), (notice, full), "{n} variables: the notice");
        } else {
            assert_ne!(open, notice, "{n} variables: the proof begins");
        }
    }
}

twin!(
    try_answers_the_sixteen_proofs_notice_on_the_stub,
    on_the_reference_os_try_answers_the_sixteen_proofs_notice,
    try_answers_the_sixteen_proofs_notice_from_16_variables_up_to_257
);
