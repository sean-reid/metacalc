//! The candidate list of the proving screen stops at 200 rows: a goal with 199 candidates lists 199, one with 200 lists
//! 200, and one with 201 lists the first 200 in the library's order.

mod support;

use support::kit::try_open;
use support::{LOGIC, db, pack_all, ui_over};

/// The labels listed for the goal of `big` when `rules` rules whose conclusion is a variable come before it.
fn listed(rules: usize) -> Vec<String> {
    let mut src = LOGIC.to_string();
    for i in 0..rules {
        src += &format!("m{i:03} $a |- ps $.\n");
    }
    src += "big $p |- ( ch -> ch ) $= wch $.\n";
    let bytes = pack_all(&db(&src)).expect("the library packs");
    let mut ui = ui_over(bytes, &[], &[]);
    try_open(&mut ui, "big");
    ui.candidates().into_iter().map(|c| c.0).collect()
}

#[test]
fn the_list_is_cut_at_200_rows_in_the_library_s_order() {
    let base = listed(0).len();
    assert!(base > 0, "the logic's own rules fit the goal: {base}");
    let at_199 = listed(199 - base);
    assert_eq!(at_199.len(), 199);
    let at_200 = listed(200 - base);
    assert_eq!(at_200.len(), 200);
    assert_eq!(at_200[..199], at_199[..], "the 200th row is the one more");
    let at_201 = listed(201 - base);
    assert_eq!(
        at_201, at_200,
        "201 candidates list the first 200, and the 201st is left out"
    );
    assert!(
        !at_201.contains(&format!("m{:03}", 200 - base)),
        "the rule that would be the 201st"
    );
}
