//! The stack of Aply refused as unchecked, measured with no status table: the lookup finds none, so ty_status reads the
//! record of the row under the cursor through the reader before the notice is pushed.

use crate::app::{In, TRY_PAGE};
use crate::rig::*;
use crate::screen::*;
use crate::stack_entry::Entry;
use crate::step::{bases, built as step_built, entered, source as step_source};
use crate::vars_rig::*;

/// The session of theorem `two` with no status table and the cursor on the row of `idi`, a theorem.
fn on_idi(real: bool) -> (Caller, u16, u16) {
    let two = number_in(&step_source(), "two");
    let idi = number_in(&step_source(), "idi");
    let (mut c, at) = entered(real, step_built(), two);
    let held = entries(&mut c);
    assert!(!held.is_empty(), "the symbol table lists its entries");
    assert!(
        held.iter().all(|e| e.2 != b"MCSTAT"),
        "the calculator holds no status table"
    );
    c.watch = (STACK_TOP - STACK_ROOM, STACK_ROOM);
    for _ in 0..10_000 {
        if !carry(&stub(&mut c, "try_idle_far", 0xA5, at, false)) {
            break;
        }
    }
    c.m().load_ram(at + 12, &[0, 0]);
    let (work, _) = bases(&mut c, two);
    let block = c
        .m()
        .read_ram(work + k("EG_SIZE") as u16, k("CB_LIST") + 3 * 255);
    let count = usize::from(block[2]);
    let row = (0..count)
        .find(|&i| {
            u16::from_le_bytes([block[k("CB_LIST") + 3 * i], block[k("CB_LIST") + 3 * i + 1]])
                == idi
        })
        .expect("idi is in the list");
    c.m().load_ram(at + 12, &[row as u8]);
    assert_eq!(
        frame_bytes(&mut c, at)[12],
        row as u8,
        "the cursor is on idi's row before the key"
    );
    (c, at, idi)
}

/// Aply on the row of theorem `idi` in the goal of `two`, which the lookup with no table leaves unchecked.
pub fn refused(real: bool) -> Vec<Entry> {
    let (mut c, at, _) = on_idi(real);
    let before = snapshot(&mut c);
    let frame = frame_bytes(&mut c, at);
    let back = stub(&mut c, "try_key_far", KEY_ENTER, at, false);
    assert_eq!(back.status(), PUSH, "the refusal is a notice");
    assert_eq!(
        pushed(&mut c)[..3],
        [KIND_NOTICE, NOTICE_TRY, k("TYT_UNCHECKED") as u8],
        "the notice is the unchecked text"
    );
    assert_eq!(
        frame_bytes(&mut c, at)[..14],
        frame[..14],
        "the frame is as it was"
    );
    assert_eq!(snapshot(&mut c), before, "the refusal changes nothing");
    vec![Entry {
        name: "key, Aply refused as unchecked".to_string(),
        back,
    }]
}

/// The reader's status for assertion `n`, which is not 0 for a record it refuses.
fn record_status(c: &mut Caller, n: u16) -> u8 {
    let input = In {
        a: 0xA5,
        f: 0xFF,
        bc: 0x1234,
        de: 0x5678,
        hl: n,
    };
    c.call(TRY_PAGE, "tyf_lib_record", input, 0x1111, false, true)
        .status()
}

/// Aply on a theorem's row whose record the reader refuses is refused as unchecked: nothing is applied.
fn aply_on_a_record_the_reader_refuses(real: bool) {
    let two = number_in(&step_source(), "two");
    let (mut c, at, idi) = on_idi(real);
    assert_eq!(record_status(&mut c, idi), 0, "the reader reads the record");
    let log = bases(&mut c, two).1;
    let steps = |c: &mut Caller| c.m().read_ram(log + 12, 2);
    let open = c.app.label("lr_open");
    c.m().load_ram(open, &[0, 0]);
    assert_ne!(record_status(&mut c, idi), 0, "the reader refuses it");
    let (before, count, frame) = (snapshot(&mut c), steps(&mut c), frame_bytes(&mut c, at));
    let back = stub(&mut c, "try_key_far", KEY_ENTER, at, false);
    assert_eq!(back.status(), PUSH, "the refusal is a notice");
    assert_eq!(
        pushed(&mut c)[..3],
        [KIND_NOTICE, NOTICE_TRY, k("TYT_UNCHECKED") as u8],
        "the notice is the unchecked text"
    );
    assert_eq!(
        frame_bytes(&mut c, at)[..14],
        frame[..14],
        "the frame is as it was"
    );
    assert_eq!(
        snapshot(&mut c),
        before,
        "nothing was applied to a variable"
    );
    assert_eq!(steps(&mut c), count, "the log holds the same steps");
}
twin!(
    aply_unreadable_stub,
    aply_unreadable_real,
    aply_on_a_record_the_reader_refuses
);
