//! The status table the three page app wrote is read and honoured by the five page app. The
//! library follows the code pages and one page moves, so a table that survived the update is what
//! keeps a user's marks. The capture below supplies the magic, the count, the next number and the
//! two bits of every assertion; the CRC-32 of its header is derived by table::header_of from the
//! library the test builds, so the table follows the library's bytes.

use crate::app::*;
use crate::builds::*;
use crate::checkrig::{Run, expected_values, host_verdicts, status_of, values_of};
use crate::counts::{right_texts, three};
use crate::shellrig::*;
use crate::store_rule::untouched;
use crate::table::{self, VAR};
use std::path::Path;

/// MCSTAT as the three page app, the tree at 0e9d8edd, left it after Run on the one stage of the
/// proofs library (crate::fixture::proofs) reached "All checked". Made with:
///
/// ```text
/// tree=$(mktemp -d)
/// git archive 0e9d8edd app scr ui fm lib kernel pw scripts Cargo.toml | tar -x -C "$tree"
/// export CARGO_TARGET_DIR=$PWD/target TILEM_SRC=/tmp/mc-tilem SPASM=$HOME/ti84-rom/spasm-src/spasm
/// MC_THREE_PAGE_TREE=$tree MC_TABLE_OUT=$PWD/crates/mcemu/tests/app_pages/fixtures/mcstat-three-pages.bin \
///     cargo test -p mcemu --locked --test app_pages -- --ignored --exact store_pages::capture_the_table_of_a_tree
/// ```
///
/// The test refuses a tree that is not three pages. The bytes are the header (magic, version, the
/// library's CRC-32, its assertion count, the next number) and two bits for each assertion.
const THREE_PAGE_TABLE: &[u8] = include_bytes!("fixtures/mcstat-three-pages.bin");
/// Offsets in the table: magic and version, CRC-32, count, next, then the values.
const CRC: std::ops::Range<usize> = 2..6;
const COUNT: std::ops::Range<usize> = 6..8;
const NEXT: std::ops::Range<usize> = 8..10;
/// The CRC-32 the capture holds, of the library's bytes at the time.
const CAPTURED_CRC: [u8; 4] = [187, 47, 30, 165];

/// The capture with the CRC-32 of `library`.
fn table_of(library: &[u8]) -> Vec<u8> {
    let mut data = THREE_PAGE_TABLE.to_vec();
    data[CRC].copy_from_slice(&table::header_of(library).0);
    data
}

/// Presses Run on the one stage of `built` and runs the app until the table says every assertion
/// is checked, and returns the table.
fn run_to_all_checked(built: &'static Built) -> Vec<u8> {
    let mut run = Run::boot(built, None);
    assert!(run.m().read_var(VAR).is_none(), "no table to begin with");
    run.m().press_key(F2);
    for _ in 0..200 {
        let (_, values) = run.next_frame();
        if values.is_some_and(|v| v.iter().all(|&x| x != 0)) {
            run.m().release_key(F2);
            return run.m().read_var(VAR).expect("the table").data;
        }
    }
    panic!("the check never finished");
}

#[test]
#[ignore = "writes a fixture from MC_THREE_PAGE_TREE to MC_TABLE_OUT, see THREE_PAGE_TABLE"]
fn capture_the_table_of_a_tree() {
    let (Ok(tree), Ok(out)) = (
        std::env::var("MC_THREE_PAGE_TREE"),
        std::env::var("MC_TABLE_OUT"),
    ) else {
        println!("MC_THREE_PAGE_TREE and MC_TABLE_OUT are not set: nothing captured");
        return;
    };
    let library = crate::fixture::proofs();
    let count = usize::from(table::header_of(&library).1);
    let built = staged_from(
        &Path::new(&tree).join("app"),
        "pages-table-tree",
        &library,
        &[count],
    );
    assert_eq!(built.used.len(), 3, "the tree is not the three page app");
    std::fs::write(out, run_to_all_checked(built)).unwrap();
}

#[test]
fn the_captured_table_is_the_proofs_librarys_with_the_hosts_verdicts() {
    let built = three();
    let library = built.library.as_ref().unwrap();
    let (crc, count) = table::header_of(library);
    let table = table_of(library);
    assert_eq!(THREE_PAGE_TABLE[..2], [0x4D, 0x01]);
    assert_eq!(THREE_PAGE_TABLE[CRC], CAPTURED_CRC, "the capture's CRC-32");
    assert_eq!(table[CRC], crc, "the library's CRC-32");
    assert_eq!(table[COUNT], count.to_le_bytes(), "its count");
    assert_eq!(table[NEXT], count.to_le_bytes(), "every one done");
    let values = values_of(&table);
    assert_eq!(
        values,
        expected_values(built, &host_verdicts(library), usize::from(count)),
        "the host model's verdicts"
    );
    for kind in [1u8, 2] {
        assert!(values.contains(&kind), "no assertion holds {kind}");
    }
}

#[test]
fn the_five_page_app_writes_the_table_the_three_page_app_wrote() {
    let library = crate::fixture::proofs();
    let count = usize::from(table::header_of(&library).1);
    let built = staged("pages-table-one", &library, &[count]);
    assert_eq!(built.used.len(), 5, "the app has five code pages");
    assert_eq!(run_to_all_checked(built), table_of(&library));
}

#[test]
fn the_five_page_app_shows_the_marks_the_three_page_table_holds() {
    let built = three();
    let table = table_of(built.library.as_ref().unwrap());
    let status = status_of(&values_of(&table));
    let mut ui = model::ui(built, &status);
    let unchecked = model::libraries(built);
    assert_ne!(
        model::frame(&ui),
        unchecked,
        "the table's marks can be told from none"
    );
    let texts = right_texts(&ui);
    for mark in [mcglyph::CHECK, mcglyph::CROSS] {
        assert!(
            texts.contains(&mark.to_string()),
            "no stage shows {mark}: {texts:?}"
        );
    }
    let mut shell = Shell::boot_with(built, Enter::Real, |m| {
        m.create_var("MCOTHER", &[1, 2, 3]).unwrap();
        m.create_typed(0x01, "L1", &[4, 5]).unwrap();
        crate::table::install(m, &table);
        m.create_var("MCOLD", &[9; 40]).unwrap();
        m.archive_var("MCOLD");
    });
    let before = shell.app.m.var_list();
    let names: Vec<&str> = before.iter().map(|v| v.1.as_str()).collect();
    assert_eq!(
        names,
        ["MCOTHER", "L1", "MCSTAT", "MCOLD"],
        "the neighbours and the table are listed"
    );
    shell.shows("the Libraries screen", &model::frame(&ui));
    for row in 0..built.stages.len() {
        let at = format!("stage {row}");
        press(&mut shell, &mut ui, built, F1, &at);
        for _ in 0..3 {
            press(&mut shell, &mut ui, built, DOWN, &at);
        }
        press(&mut shell, &mut ui, built, CLEAR, &at);
        press(&mut shell, &mut ui, built, DOWN, &at);
    }
    let var = shell.app.m.read_var(VAR).expect("the table is still there");
    assert_eq!(var.data, table, "the table's bytes");
    assert!(!var.archived, "the table stays in RAM");
    assert_eq!(
        shell.app.m.var_list(),
        before,
        "every variable, name, size and byte"
    );
}

#[test]
fn one_changed_byte_of_the_tables_key_makes_it_another_librarys() {
    let built = three();
    let table = table_of(built.library.as_ref().unwrap());
    for at in CRC.chain(COUNT) {
        let mut data = table.clone();
        data[at] ^= 0x01;
        untouched(built, &format!("byte {at} changed"), data);
    }
}
