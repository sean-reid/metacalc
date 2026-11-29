//! The sections screen on the reference OS over every title of ring's stages, in the walks of the stub's
//! sections_walk: every key's frame compared with the model's, the LCD's memory and a forced full draw,
//! the rows sent bounded below by the model and equal to the rule's, and the frames counted by what the
//! blit sent against the count the rule gives.

use crate::frame_rig::{Kinds, kinds_of, reset_mask_counts};
use crate::list_real::RING;
use crate::list_rig::*;
use crate::sections_big::mirror;
use crate::sections_rig::*;
use crate::shellrig::*;
use mcui::Key;

/// The sections screen of ring's `stage` on the reference OS, opened from the list's first assertion
/// and taken to the first title.
fn opened(stage: usize) -> Lister {
    let mut list = Lister::on_rom(stage);
    list.open_on_rom();
    list.open_sections();
    list.goto_title(0);
    list
}

/// The frames counted since `before`.
fn since(before: &Kinds) -> Kinds {
    let now = kinds_of(KIND_SECTIONS);
    Kinds {
        view: now.view - before.view,
        scrolled: now.scrolled - before.scrolled,
        full: now.full - before.full,
    }
}

/// What the rule says one key sends: UP and DOWN that move the cursor send the rows they changed, six
/// when the first title moves; every other key that moves sends everything.
fn kind_of(at: (usize, usize), scan: u8, len: usize, kinds: &mut Kinds) -> (usize, usize) {
    let Some(to) = mirror(at.0, at.1, scan, len) else {
        return at;
    };
    match scan {
        UP | DOWN if to.1 == at.1 => kinds.view += 1,
        UP | DOWN => kinds.scrolled += 1,
        _ => kinds.full += 1,
    }
    to
}

/// Presses the keys of `walk` from the first title, each frame checked, and returns the kinds of frame
/// the rule says they sent. The frame the screen opens with is one more full frame.
fn walked(list: &mut Lister, walk: &[(u8, Key, usize)]) -> Kinds {
    let len = list.sections().len;
    let mut kinds = Kinds {
        view: 0,
        scrolled: 0,
        full: 0,
    };
    let mut at = (0, 0);
    let base = list.run.shell.counts();
    assert_eq!(
        (list.sections().cursor, list.sections().top),
        at,
        "the walk starts at the first title"
    );
    for &(scan, key, times) in walk {
        for _ in 0..times {
            let drew = list.sections_key(scan, key);
            let to = kind_of(at, scan, len, &mut kinds);
            assert_eq!(drew, to != at, "key {scan:02X} from {at:?}");
            at = to;
            assert_eq!(
                (list.sections().cursor, list.sections().top),
                at,
                "the rule's position"
            );
        }
    }
    list.run
        .shell
        .counts()
        .since(base)
        .assert_every_frame_checked_both_ways(
            "a ring walk's frames",
            kinds.view + kinds.scrolled + kinds.full,
        );
    kinds
}

/// Down to the last title and one more, up to the first and one more.
fn row_walk(len: usize) -> [(u8, Key, usize); 2] {
    [(DOWN, Key::Down, len), (UP, Key::Up, len)]
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_a_walk_by_row_over_every_title_of_ring_sends_the_rows_the_rule_gives() {
    let counts = title_counts(crate::built::shipped_staged());
    assert_eq!(counts.len(), 3);
    reset_lcd_checks();
    reset_mask_counts();
    let mut want = Kinds {
        view: 0,
        scrolled: 0,
        full: 0,
    };
    for (stage, &len) in counts.iter().enumerate() {
        assert!(len > 6, "stage {stage} scrolls");
        let mut list = opened(stage);
        assert_eq!(list.sections().len, len);
        let before = kinds_of(KIND_SECTIONS);
        let got = walked(&mut list, &row_walk(len));
        println!("ROM ring stage {stage}: {len} titles, rule {got:?}");
        assert_eq!(
            since(&before),
            got,
            "stage {stage}: frames by what the blit sent"
        );
        want.view += got.view;
        want.scrolled += got.scrolled;
        want.full += got.full;
    }
    assert_eq!(
        want,
        Kinds {
            view: 30,
            scrolled: 412,
            full: 0
        },
        "the rule's counts: 10 in view and 2 (len - 6) scrolled a stage, none full"
    );
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_a_walk_by_page_and_a_mixed_walk_over_ring_send_the_rows_the_rule_gives() {
    reset_lcd_checks();
    reset_mask_counts();
    let mut list = opened(RING);
    let len = list.sections().len;
    let pages = len.div_ceil(6);
    let before = kinds_of(KIND_SECTIONS);
    let want = walked(
        &mut list,
        &[
            (RIGHT, Key::Right, pages),
            (LEFT, Key::Left, pages),
            (DOWN, Key::Down, 7),
            (UP, Key::Up, 2),
            (RIGHT, Key::Right, 1),
            (DOWN, Key::Down, 1),
            (LEFT, Key::Left, 1),
            (UP, Key::Up, 1),
        ],
    );
    println!("ROM ring by page and mixed: rule {want:?}");
    assert!(want.view > 0 && want.scrolled > 0 && want.full > 0);
    assert_eq!(since(&before), want, "frames by what the blit sent");
}
