//! Text the calculator sends is shown with its control and direction characters escaped.

use std::fmt::Write;

/// Characters that show nothing themselves and change how the text around them is shown.
fn is_format(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// `text` with every control and format character written as `\u{..}`, so the calculator cannot
/// move the cursor, set a title, change the colours of the terminal or turn a name around.
pub fn show(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_control() || is_format(c) {
            let _ = write!(out, "\\u{{{:x}}}", c as u32);
        } else {
            out.push(c);
        }
    }
    out
}
