//! Writes the calculator font as an assembler include.

use mcglyph::z80::fonts_include;
use std::process::ExitCode;
use std::{env, fs};

const USAGE: &str = "usage: mcglyph z80 OUT.inc
Writes the font as an assembler include for the Z80 canvas: the glyph tables at the labels ui_font and
ui_key_font, with UI_FONT_GLYPHS and UI_FONT_CH_<hex> (and UI_KEY_FONT_...) for the codes.";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let [command, output] = args.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if command != "z80" {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    match fs::write(output, fonts_include()) {
        Ok(()) => {
            println!("{output}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{output}: {e}");
            ExitCode::from(2)
        }
    }
}
