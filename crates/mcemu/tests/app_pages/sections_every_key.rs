//! Every key that is not UP or DOWN from every cursor place of a stage that scrolls by one: the page
//! moves are full and right, the keys that leave give the list's full frame, and the keys that mean
//! nothing here draw nothing. Each frame goes through the rig's checks (frame_rig.rs).

use crate::sections_partial::{at, patch, place};
use crate::sections_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::Walker;
use mcui::Key;

/// `rich`'s stage 3: seven titles, so the first one shown is 0 or 1.
const STAGE: usize = 3;
const LEN: usize = 7;

/// Every (cursor, first title shown) the screen can be at with seven titles.
fn places() -> Vec<(usize, usize)> {
    let all: Vec<(usize, usize)> = (0..LEN)
        .flat_map(|cursor| (0..=1).map(move |top| (cursor, top)))
        .filter(|&(cursor, top)| top <= cursor && cursor < top + 6)
        .collect();
    assert_eq!(all.len(), 12);
    all
}

fn opened_at(cursor: usize, top: usize) -> Walker {
    let mut walker = Walker::on_list(rich(), None, STAGE);
    assert_eq!(walker.list.open_sections().len, LEN);
    place(&mut walker.list, cursor, top);
    walker
}

#[test]
fn the_page_keys_the_f_keys_and_a_letter_from_every_cursor_place_are_the_models() {
    let mut moved = 0;
    let mut stayed = 0;
    for (cursor, top) in places() {
        for (name, scan, key) in [
            ("left", LEFT, Key::Left),
            ("right", RIGHT, Key::Right),
            ("f3", F3, Key::F3),
            ("letter", LETTER, Key::Letter('A')),
        ] {
            let at_name = format!("{name} from ({cursor}, {top})");
            let mut walker = opened_at(cursor, top);
            let list = &mut walker.list;
            let (was, frame, blits) = (at(list), list.run.frame(), list.run.blits());
            let drew = list.key(scan, key);
            assert_eq!(list.run.top_kind(), KIND_SECTIONS, "{at_name}");
            if drew {
                assert_eq!(crate::sections_partial::sent(list), 0xFF, "{at_name}");
                assert_ne!(at(list), was, "{at_name}: the cursor moved");
                moved += 1;
            } else {
                assert_eq!(list.run.blits(), blits, "{at_name}: no frame");
                assert_eq!(list.run.frame(), frame, "{at_name}: the frame is as it was");
                assert_eq!(at(list), was, "{at_name}");
                assert_eq!(patch(list), 0, "{at_name}: a staying key leaves no flag");
                stayed += 1;
            }
            assert_eq!(drew, matches!(name, "left" | "right") && at(list) != was);
        }
    }
    println!("{moved} page moves and {stayed} keys that stayed");
    assert_eq!(moved, 22, "LEFT from 11 places and RIGHT from 11");
    assert_eq!(
        stayed, 26,
        "F3 and a letter from 12, LEFT at the first title, RIGHT at the last"
    );
}

#[test]
fn enter_f1_and_clear_from_every_cursor_place_give_the_lists_full_frame() {
    let mut left = 0;
    for (cursor, top) in places() {
        for (name, scan, key) in [
            ("enter", ENTER, Key::Enter),
            ("f1", F1, Key::F1),
            ("clear", CLEAR, Key::Clear),
        ] {
            let at_name = format!("{name} from ({cursor}, {top})");
            let mut walker = opened_at(cursor, top);
            let list = &mut walker.list;
            assert_eq!(list.run.depth(), 3);
            list.leave(scan, key);
            assert_eq!(
                list.run.top_kind(),
                KIND_LIST,
                "{at_name}: the list is on top"
            );
            assert_eq!(list.run.depth(), 2, "{at_name}");
            left += 1;
        }
    }
    assert_eq!(left, 36);
}
