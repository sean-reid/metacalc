//! Interrupts on the My proofs screen: the enter, the draw and every key it answers leave them as they found them, on and off.

use crate::myp_frames::mixed;
use crate::myp_rig::*;
use crate::screen::{KEY_DOWN, KEY_ENTER, KEY_F1, KEY_F5, KEY_UP, PUSH, REDRAW, stub};
use crate::vars_rig::{os_name, twin};

/// A draw answers nothing.
const ANY: u8 = 0xFF;

fn each_routine_leaves_the_interrupts_as_it_found_them(real: bool) {
    let plants = mixed(7);
    let steps: [(&str, u8, u8); 12] = [
        ("myp_enter_far", 0xA5, 0),
        ("myp_draw_far", 0xA5, ANY),
        ("myp_key_far", KEY_DOWN, REDRAW),
        ("myp_key_far", KEY_UP, REDRAW),
        ("myp_key_far", KEY_F5, REDRAW),
        ("myp_draw_far", 0xA5, ANY),
        ("myp_key_far", KEY_F5, REDRAW),
        ("myp_key_far", KEY_F5, REDRAW),
        ("myp_draw_far", 0xA5, ANY),
        ("myp_key_far", KEY_F1, REDRAW),
        ("myp_draw_far", 0xA5, ANY),
        ("myp_key_far", KEY_ENTER, PUSH),
    ];
    for ei in [false, true] {
        let mut s = open(real, &plants);
        for (i, (label, a, answer)) in steps.into_iter().enumerate() {
            let back = stub(&mut s.c, label, a, s.at, ei);
            let at = format!("{}, ei {ei}, step {i} {label} {a:02X}", os_name(real));
            assert_eq!(back.regs.iff1 != 0, ei, "{at}: interrupts");
            if answer != ANY {
                assert_eq!(back.status(), answer, "{at}: the answer");
            }
        }
        let count = s.c.app.label("MP_COUNT");
        let held = s.c.m().read_ram(count, 1);
        assert_eq!(held[0], 6, "the delete took one of the 7 proofs");
    }
}

twin!(
    each_routine_leaves_the_interrupts_as_it_found_them_on_the_stub,
    on_the_reference_os_each_routine_leaves_the_interrupts_as_it_found_them,
    each_routine_leaves_the_interrupts_as_it_found_them
);
