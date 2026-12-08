//! ts_count on both OSes: an AppVar is counted when its name is MP and four of 0 to 9 and A to F, whatever its place in the
//! table and whether it is archived, and nothing else is.

use crate::app::{In, TRY_PAGE};
use crate::os_rig::{archive, delete_archived, stack_depth};
use crate::rig::*;
use crate::vars_rig::*;

fn count(c: &mut Caller) -> u8 {
    session_call(c, "ts_count", 0xA5, 0).status()
}

/// Makes the AppVar `name` and changes its entry's type to `ty` when given.
fn make_as(c: &mut Caller, name: &str, ty: Option<u8>) {
    make(c, name, 20, 0);
    if let Some(ty) = ty {
        let (top, ..) = entry_of(c, name);
        c.m().load_ram(top, &[ty]);
    }
}

/// Every name that differs from a counted one by one character, one position and one character at a time, and the names of
/// the wrong length, prefix or type; then the names that are counted, with the first and last character of each class in each
/// position. The count is asserted after every one.
fn the_count_takes_exactly_mp_and_four_upper_case_hex_digits(real: bool) {
    let mut c = caller(real);
    assert_eq!(count(&mut c), 0, "no variable yet");
    let mut asserted = 0;
    for pos in 0..4 {
        for bad in ['/', ':', '@', 'G', '`', 'a', 'g'] {
            let mut digits = ['0'; 4];
            digits[pos] = bad;
            let name = format!("MP{}", digits.iter().collect::<String>());
            make_as(&mut c, &name, None);
            assert_eq!(count(&mut c), 0, "{name} is not a proof");
            asserted += 1;
        }
    }
    for name in [
        "MP", "MP0", "MP00", "MP000", "MP00000", "MP000000", "MQ0001", "NP0001", "mP0001", "Mp0001",
    ] {
        make_as(&mut c, name, None);
        assert_eq!(count(&mut c), 0, "{name} is not a proof");
        asserted += 1;
    }
    for (name, ty) in [("MP0008", 0x05), ("MP0009", 0x01), ("MP000A", 0x06)] {
        make_as(&mut c, name, Some(ty));
        assert_eq!(count(&mut c), 0, "{name} of type {ty:02X} is not a proof");
        asserted += 1;
    }
    assert_eq!(asserted, 41, "every name that is not a proof was made");
    let mut counted = 0;
    for pos in 0..4 {
        for good in ['0', '9', 'A', 'F'] {
            let mut digits = ['5'; 4];
            digits[pos] = good;
            let name = format!("MP{}", digits.iter().collect::<String>());
            make_as(&mut c, &name, None);
            counted += 1;
            assert_eq!(usize::from(count(&mut c)), counted, "{name} is a proof");
        }
    }
    assert_eq!(counted, 16);
    let all = entries(&mut c)
        .iter()
        .filter(|e| e.1 == APPVAR && e.2.len() == 6 && e.2.starts_with(b"MP"))
        .count();
    assert_eq!(
        all,
        28 + 16,
        "a test of the length and of MP alone would count the 28 look-alikes too"
    );
}

fn a_proof_is_counted_archived_and_after_a_delete_from_the_start_the_middle_and_the_end(
    real: bool,
) {
    let mut c = caller(real);
    for (name, counted) in [
        ("MP0001", 1),
        ("MPG001", 1),
        ("MP0002", 2),
        ("MP00g3", 2),
        ("MP0003", 3),
        ("MP0004", 4),
        ("MP2G4F", 4),
        ("MP0005", 5),
    ] {
        make(&mut c, name, 20, 0);
        assert_eq!(count(&mut c), counted, "after {name}");
    }
    archive(&mut c, real, "MP0003");
    let (_, _, _, at) = entry_of(&mut c, "MP0003");
    assert!(
        (0x4000..0x8000).contains(&at),
        "MP0003 is in flash, its entry at {at:04X}"
    );
    assert_eq!(count(&mut c), 5, "an archived proof is counted");
    delete(&mut c, "MP0001");
    assert_eq!(count(&mut c), 4, "after the first one made is deleted");
    delete_archived(&mut c, "MP0003");
    assert_eq!(
        count(&mut c),
        3,
        "after the archived one in the middle is deleted"
    );
    delete(&mut c, "MP0005");
    assert_eq!(count(&mut c), 2, "after the last one made is deleted");
    delete(&mut c, "MPG001");
    delete(&mut c, "MP2G4F");
    assert_eq!(
        count(&mut c),
        2,
        "a delete of what is not a proof changes nothing"
    );
    delete(&mut c, "MP0002");
    delete(&mut c, "MP0004");
    assert_eq!(count(&mut c), 0, "none left");
}

/// The stack of a count over 3 proofs and a look-alike: the deepest path is the count, ts_is_proof, ts_nibble_high and ts_unhex.
fn the_count_takes_8_bytes_of_stack(real: bool) {
    let mut c = caller(real);
    for name in ["MP0001", "MPG002", "MP0003", "MP0004"] {
        make(&mut c, name, 20, 0);
    }
    c.watch = (STACK_TOP - STACK_ROOM, STACK_ROOM);
    let input = In {
        a: 0xA5,
        f: 0xFF,
        bc: 0x1234,
        de: 0x5678,
        hl: 0,
    };
    let back = c.call(TRY_PAGE, "ts_count", input, 0x1111, false, true);
    assert_eq!(back.status(), 3, "the count the stack is measured over");
    assert!(!back.writes.is_empty(), "the watch armed");
    assert_eq!(stack_depth(&back), 8);
}

twin!(
    the_count_takes_8_bytes_of_stack_on_the_stub,
    on_the_reference_os_the_count_takes_8_bytes_of_stack,
    the_count_takes_8_bytes_of_stack
);
twin!(
    the_count_takes_exactly_mp_and_four_upper_case_hex_digits_on_the_stub,
    on_the_reference_os_the_count_takes_exactly_mp_and_four_upper_case_hex_digits,
    the_count_takes_exactly_mp_and_four_upper_case_hex_digits
);
twin!(
    a_proof_is_counted_archived_and_after_deletes_at_the_start_the_middle_and_the_end,
    on_the_reference_os_a_proof_is_counted_archived_and_after_deletes,
    a_proof_is_counted_archived_and_after_a_delete_from_the_start_the_middle_and_the_end
);
