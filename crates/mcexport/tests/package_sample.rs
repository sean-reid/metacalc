//! Writes one proof of the library `MC_RING_LIBRARY` names as the .8xv file `mcsend --fetch` leaves,
//! for scripts/test-package-mcexport.sh, which gives it to the packed mcexport. Run with --ignored.

use mcedit::Catalog;
use mcedit::oracle::{End, drive};
use mcexport::OK;
use mcexport::tifile::write_appvar;
use mcpack::library;
use mcpack::mm::{self, Grammar};

#[test]
#[ignore = "needs the built library"]
fn a_finished_proof_of_the_library_is_saved_as_the_calculator_holds_it() {
    let library_path = std::env::var("MC_RING_LIBRARY").expect("MC_RING_LIBRARY names ring.mclib");
    let out = std::env::var("MC_RING_PROOF").expect("MC_RING_PROOF names the .8xv to write");
    let mclib = std::fs::read(library_path).unwrap();
    let text = library::export(&mclib).unwrap();
    let db = mm::parse(text.clone().into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, library::crc32(&mclib[8..]));
    let dir = std::path::Path::new(&out).parent().unwrap();
    let mclib_file = dir.join("sample.mclib");
    let mm_file = dir.join("sample.mm");
    std::fs::write(&mclib_file, &mclib).unwrap();
    std::fs::write(&mm_file, &text).unwrap();
    for theorem in db.theorems() {
        let Ok(driven) = drive(&catalog, theorem) else {
            continue;
        };
        if !matches!(driven.end, End::Finished) {
            continue;
        }
        let number = catalog.number(theorem).unwrap();
        let file = write_appvar(&format!("MP{number:04X}"), &driven.trial.save(None)).unwrap();
        std::fs::write(&out, file).unwrap();
        let args = [
            "mcexport",
            &out,
            "--library",
            &mclib_file.display().to_string(),
            "--database",
            &mm_file.display().to_string(),
        ];
        let code = mcexport::run(args, &mut Vec::new(), &mut Vec::new());
        if code == OK {
            std::fs::remove_file(mclib_file).unwrap();
            std::fs::remove_file(mm_file).unwrap();
            std::fs::write(format!("{out}.label"), &db.stmt(theorem).label).unwrap();
            return;
        }
    }
    panic!("no theorem of the library finished and exported");
}
