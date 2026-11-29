//! What the watch of the sections screen's partial moves asserts about the key it watches: the case the
//! key left, read from the model, is the one SX_CASE holds, and the rows the draw changed are the case's.

use crate::frame_rig::rows_differing;
use crate::list_rig::Lister;
use mcui::Key;

/// SX_VIEW, SX_DOWN and SX_UP, which sections_key writes to SX_CASE.
const CASES: [u8; 3] = [0, 1, 2];

/// The cursor and the first title shown the model has.
pub fn place_of(list: &Lister) -> (usize, usize) {
    let at = list.sections();
    (at.cursor, at.top)
}

/// The model takes the key the watch pressed; the place after it says which case the key left, in view
/// or scrolled by one, and SX_CASE holds the matching value.
pub fn assert_case(list: &mut Lister, name: &str, key: Key, was: (usize, usize)) {
    list.ui.press(key);
    list.log.push(key);
    let now = place_of(list);
    let want = match now.1.cmp(&was.1) {
        std::cmp::Ordering::Equal => CASES[0],
        std::cmp::Ordering::Greater => CASES[1],
        std::cmp::Ordering::Less => CASES[2],
    };
    assert_eq!(
        name.ends_with("in view"),
        want == CASES[0],
        "{name}: the model's move from {was:?} to {now:?}"
    );
    assert_ne!(now, was, "{name}: the cursor moved");
    let at = list.run.shell.app.label("SX_CASE");
    assert_eq!(list.run.shell.peek(at, 1)[0], want, "{name}: SX_CASE");
}

/// The rows the draw changed in the frame are the title row and two rows in view, and rows 0 to 6 when
/// the first title moves.
pub fn assert_rows(name: &str, before: &[u8], after: &[u8]) {
    let rows = rows_differing(before, after);
    println!("{name}: frame rows the draw changed {rows:08b}");
    if name.ends_with("in view") {
        assert!(
            rows != 0 && rows & !0x7F == 0 && rows.count_ones() <= 3,
            "{name}: a move in view changes the title row and two rows, changed {rows:08b}"
        );
    } else if name.ends_with("scrolled") {
        assert!(
            rows != 0 && rows & !0x7F == 0,
            "{name}: a scroll leaves row 7 alone, changed {rows:08b}"
        );
    }
}
