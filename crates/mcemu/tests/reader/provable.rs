//! What it costs to find the id of the constant named `|-` by asking lib_symbol_name for ids from
//! 0 up: the id pw_shape takes in A, which the reader has no lookup for.

use crate::support::*;

/// The ids a scan asks, the T-states of those calls without the driver's, and the id it finds.
struct Scan {
    calls: usize,
    tstates: u32,
    found: Option<u8>,
}

/// Asks for ids from 0 while they name constants: a constant answers with C = FFh, a variable with
/// the id of its typecode, which ends the scan.
fn scan(rig: &mut Rig) -> Scan {
    let regs = |id| Regs {
        a: id,
        de: BUF,
        ..Regs::default()
    };
    let base = rig.call("CALL_NOP", regs(0)).tstates;
    let mut done = Scan {
        calls: 0,
        tstates: 0,
        found: None,
    };
    for id in 0..=255u8 {
        let out = rig.call("LIB_SYMBOL_NAME", regs(id));
        done.calls += 1;
        done.tstates += out.tstates - base;
        if out.status() != ST_OK || out.bc as u8 != 0xFF {
            break;
        }
        if rig.peek(BUF, usize::from(out.bc >> 8)) == b"|-" {
            done.found = Some(id);
            break;
        }
    }
    done
}

/// A figure within 2% above and 5% below the one measured.
fn near(what: &str, got: u32, measured: u32) {
    assert!(
        got <= measured + measured / 50 && got >= measured - measured / 20,
        "{what}: {got} against {measured} measured"
    );
}

/// (library, the id of `|-`, calls, T-states, the constants it holds).
const SHIPPED: [(&str, u8, usize, u32, usize); 3] = [
    ("prop", 5, 6, 11550, 15),
    ("pred", 5, 6, 11550, 23),
    ("ring", 5, 6, 11550, 123),
];

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn finding_the_provable_typecode_by_name_costs_a_few_calls_on_each_shipped_library() {
    let dir = std::env::var("MC_LIBRARIES").expect("MC_LIBRARIES names the built libraries");
    for (name, id, calls, tstates, constants) in SHIPPED {
        let bytes = std::fs::read(format!("{dir}/{name}.mclib")).expect("library reads");
        let library = decoded(&bytes);
        let host = library.constants.iter().position(|c| c == "|-").unwrap();
        let mut rig = Rig::with_library(&bytes);
        rig.open_ok();
        let done = scan(&mut rig);
        println!(
            "{name}: `|-` is id {host} of {} constants, found after {} calls, {} T-states",
            library.constants.len(),
            done.calls,
            done.tstates
        );
        assert_eq!(done.found, Some(host as u8), "{name}");
        assert_eq!(library.constants.len(), constants, "{name}: constants");
        assert_eq!((usize::from(id), done.calls), (host, calls), "{name}");
        near(name, done.tstates, tstates);
        assert!(done.tstates > 0, "{name}");
    }
}

#[test]
fn a_library_with_no_provable_typecode_ends_the_scan_at_its_first_variable_and_asks_past_the_last_symbol_are_refused()
 {
    let src = "$c wff ( ) $.\n$v p q $.\nwp $f wff p $.\nwq $f wff q $.\nwi $a wff ( p q ) $.\n";
    let bytes = pack_all(&parse(src));
    let library = decoded(&bytes);
    assert!(!library.constants.iter().any(|c| c == "|-"));
    let mut rig = Rig::with_library(&bytes);
    rig.open_ok();
    let done = scan(&mut rig);
    assert_eq!(done.found, None);
    assert_eq!(
        done.calls,
        library.constants.len() + 1,
        "every constant, then the first variable"
    );
    let symbols = library.constants.len() + library.variables.len();
    assert_ne!(
        rig.symbol_name(symbols as u8 - 1).2,
        0xFF,
        "the last id is a variable"
    );
    let (status, ..) = rig.symbol_name(symbols as u8);
    assert_eq!(status, ST_INDEX, "the first id past the last symbol");
}
