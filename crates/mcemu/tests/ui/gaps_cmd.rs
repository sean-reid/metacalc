//! The gap from the last status poll to the write of every command a partial blit sends, and how
//! many of each kind it sends.

use crate::blit::SETTINGS;
use crate::gaps::{CMD, Step, WINDOWS, data_masks, runs, steps, trace};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Mode1,
    Mode2,
    Column,
    Row,
}

fn kind(s: &Step) -> Kind {
    match s.value {
        0x01 => Kind::Mode1,
        0x05 => Kind::Mode2,
        0x20..=0x2B => Kind::Column,
        0x80..=0xBF => Kind::Row,
        v => panic!("command {v:02X} is not one a blit sends"),
    }
}

/// Last poll to write, in clocks, of the two mode commands and a column command: the same
/// instructions the full frame has before them, so the reference's figure, at each of `SETTINGS`.
const SAME: [[u32; 3]; 4] = [[31, 31, 37], [31, 31, 37], [28, 28, 34], [28, 28, 34]];

/// Last poll to write of a row command, which only the partial path sends with an operand other
/// than 80h or after data. It is 3 clocks under the full frame's 80h: one 4 T-state load of the
/// operand sits between the poll and the write, where the full frame has a 7 T-state one.
const ROW: [u32; 4] = [28, 28, 25, 25];

/// Last poll to write of the full frame's row command, which loads its operand in 7 T-states.
const ROW_FULL: [u32; 4] = [31, 31, 28, 28];

/// The command writes the sweep checks: 4 settings, 2 windows, 14 masks.
const CHECKED: usize = 3680;

fn commands(settings: (mcemu::Speed, bool), window: u32, mask: u8, reference: bool) -> Vec<Step> {
    steps(&trace(settings, window, mask, reference))
        .into_iter()
        .filter(|s| s.port == CMD)
        .collect()
}

fn befores(sent: &[Step], of: Kind) -> BTreeSet<u32> {
    sent.iter()
        .filter(|s| kind(s) == of)
        .map(|s| s.before)
        .collect()
}

#[test]
fn the_full_frame_gives_the_commands_the_gaps_the_partial_path_must_match() {
    for (n, settings) in SETTINGS.into_iter().enumerate() {
        for window in WINDOWS {
            let sent = commands(settings, window, 0xFF, true);
            assert_eq!(sent.len(), 26, "{settings:?}: the commands of a full frame");
            let at = format!("{settings:?} window {window}");
            for (i, of) in [Kind::Mode1, Kind::Mode2, Kind::Column]
                .into_iter()
                .enumerate()
            {
                assert_eq!(
                    befores(&sent, of),
                    BTreeSet::from([SAME[n][i]]),
                    "{at}: {of:?}"
                );
            }
            assert_eq!(
                befores(&sent, Kind::Row),
                BTreeSet::from([ROW_FULL[n]]),
                "{at}: row"
            );
        }
    }
}

#[test]
fn every_command_of_a_partial_blit_waits_its_gap_from_the_last_poll_and_each_kind_is_sent_as_often_as_the_mask_says()
 {
    let mut checked = 0;
    for (n, settings) in SETTINGS.into_iter().enumerate() {
        for window in WINDOWS {
            for mask in data_masks() {
                let at = format!("{settings:?} window {window} mask {mask:02X}");
                let sent = commands(settings, window, mask, false);
                let count = |of| sent.iter().filter(|s| kind(s) == of).count();
                assert_eq!(count(Kind::Mode1), 1, "{at}: mode 1");
                assert_eq!(count(Kind::Mode2), 1, "{at}: mode 2");
                assert_eq!(count(Kind::Column), 12, "{at}: column commands");
                assert_eq!(count(Kind::Row), 12 * runs(mask), "{at}: row commands");
                assert_eq!(sent.len(), 14 + 12 * runs(mask), "{at}: commands");
                for (i, of) in [Kind::Mode1, Kind::Mode2, Kind::Column]
                    .into_iter()
                    .enumerate()
                {
                    assert_eq!(
                        befores(&sent, of),
                        BTreeSet::from([SAME[n][i]]),
                        "{at}: {of:?}"
                    );
                }
                assert_eq!(
                    befores(&sent, Kind::Row),
                    BTreeSet::from([ROW[n]]),
                    "{at}: row"
                );
                checked += sent.len();
            }
        }
    }
    println!("{checked} command writes checked");
    assert_eq!(checked, CHECKED);
}
