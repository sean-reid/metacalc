//! A refusal after ts_open leaves no variable of the session, whatever the heap held under the new log. The
//! theorem has 45 disjoint pairs, past the engine's 40, which the theorem screen's flag stops at the door; the
//! frame here comes with that flag clear, so eg_start itself refuses after both variables are made. Each body
//! runs on the stub OS and, ignored, on the reference OS.

use crate::app::Built;
use crate::mirror::Mirror;
use crate::rig::*;
use crate::screen::*;
use crate::support::{pack_all, parse};
use crate::vars_rig::*;
use mcedit::Catalog;
use mcpack::mm::Grammar;
use std::sync::OnceLock;

const SYNTAX: u8 = 2;

fn source() -> String {
    let vars = "a b c d e f g h i j";
    let mut s = format!("$c ( ) -> wff |- $.\n$v {vars} $.\n");
    for v in vars.split(' ') {
        s += &format!("w{v} $f wff {v} $.\n");
    }
    s += "wim $a wff ( a -> b ) $.\n";
    let mut term = String::from("j");
    for v in "abcdefghi".chars().rev() {
        term = format!("( {v} -> {term} )");
    }
    s += &format!(
        "${{\n$d {vars} $.\nover.1 $e |- {term} $.\nover $p |- {term} $= over.1 $.\n$}}\n"
    );
    s
}

fn number() -> u16 {
    let db = parse(&source());
    let bytes = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let crc = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let catalog = Catalog::new(&db, &grammar, crc);
    Mirror::new(&db, catalog, &bytes).number("over") as u16
}

fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| crate::app::around("try-leftover", &pack_all(&parse(&source()))))
}

fn names(c: &mut Caller) -> Vec<String> {
    snapshot(c)
        .vars
        .into_iter()
        .map(|v| String::from_utf8(v.name).unwrap())
        .collect()
}

/// Try on the theorem whose start the engine refuses, with all the free heap holding A5h: the stub's own fill
/// puts it there, and the reference OS is given it, since it keeps it past a new variable's first 60 bytes.
fn a_refusal_after_the_open_leaves_nothing_whatever_the_heap_held(real: bool) {
    let n = number();
    let mut c = caller_on(built(), real);
    leave_free(&mut c, NEW_NEEDS + 500);
    let (low, high) = (word(&mut c, FPS), word(&mut c, OPS));
    if real {
        c.m()
            .load_ram(low, &vec![0xA5; usize::from(high - low) + 1]);
    }
    let frame = put_frame(&mut c, n);
    let before = snapshot(&mut c);
    assert_eq!(stub(&mut c, "try_enter_far", 0, frame, false).status(), 0);
    assert_eq!(
        frame_bytes(&mut c, frame)[..3],
        [KIND_NOTICE, NOTICE_TRY, SYNTAX],
        "eg_start refused"
    );
    let left = names(&mut c);
    let log = snapshot(&mut c)
        .vars
        .into_iter()
        .find(|v| v.name.starts_with(b"MP"))
        .map(|v| v.data[..16].to_vec());
    assert!(
        !left.iter().any(|v| v.starts_with("MP") || v == "MCWORK"),
        "{}: {left:?} remain, the log starts {log:02X?}",
        os_name(real)
    );
    assert_eq!(snapshot(&mut c), before, "the variables and the free RAM");
}
twin!(
    leftover_stub,
    leftover_real,
    a_refusal_after_the_open_leaves_nothing_whatever_the_heap_held
);
