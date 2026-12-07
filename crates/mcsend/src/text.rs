//! Text the calculator sends is shown with its control characters escaped.

use std::fmt::Write;

/// `text` with every control character written as `\u{..}`, so the calculator cannot move the
/// cursor, set a title or change the colours of the terminal it is printed on.
pub fn show(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_control() {
            let _ = write!(out, "\\u{{{:x}}}", c as u32);
        } else {
            out.push(c);
        }
    }
    out
}
