//! The OS's own screen as the probes' ROM tests read it: its text rows and the lit pixels.

#![allow(dead_code)]

use super::realos::{RealOs, write_pgm};

pub const TEXT_SHADOW: usize = 0x508;
pub const CONTRAST: usize = 0x447;

/// The OS's text rows, and the lit pixels of the screen.
pub fn text(os: &mut RealOs) -> Vec<String> {
    os.ram(TEXT_SHADOW, 128)
        .chunks(16)
        .map(|row| {
            row.iter()
                .map(|&c| {
                    if (0x20..0x7F).contains(&c) {
                        c as char
                    } else {
                        ' '
                    }
                })
                .collect()
        })
        .collect()
}

/// Each row of the screen starts with its text and shows nothing after it: the text shadow keeps
/// what a cleared screen no longer shows, so the pixels are checked too. The screen is written
/// to the target tree as `prefix-name.pgm`.
pub fn assert_screen(os: &mut RealOs, prefix: &str, name: &str, rows: &[&str]) {
    assert_eq!(rows.len(), 8, "{name}: eight rows");
    let (text, lcd) = (text(os), os.screen());
    write_pgm(&format!("{prefix}-{}.pgm", name.replace(' ', "-")), &lcd);
    for (r, want) in rows.iter().enumerate() {
        assert!(
            text[r].starts_with(want),
            "{name}: row {r} is {:?}, want {want:?}",
            text[r]
        );
        let lit = |cols: std::ops::Range<usize>| {
            (r * 8..r * 8 + 8).any(|y| {
                lcd[y * 96 + cols.start..y * 96 + cols.end]
                    .iter()
                    .any(|&p| p)
            })
        };
        assert_eq!(
            lit(0..want.len() * 6),
            !want.is_empty(),
            "{name}: row {r} shows {want:?}"
        );
        assert!(
            !lit(want.len() * 6..96),
            "{name}: row {r} shows more than {want:?}"
        );
    }
}
