//! The key names of a script against the OS's own tables, which the stub's key tests tie to the
//! reference OS.

#[allow(dead_code)]
#[path = "../common/keytables.rs"]
mod keytables;

use keytables::{ALPHA, PLAIN};
use mcemu::drive::{KEYS, key_named};

fn scan(name: &str) -> u8 {
    key_named(name)
        .unwrap_or_else(|| panic!("no key named {name}"))
        .scan
}

#[test]
fn every_name_is_one_key_of_the_pad_and_a_name_has_one_scancode() {
    for (i, key) in KEYS.iter().enumerate() {
        assert!(
            (1..=56).contains(&key.scan),
            "{}: scancode {:02X}",
            key.name,
            key.scan
        );
        assert_ne!(key.scan, 0x29, "{} is the ON key", key.name);
        for other in &KEYS[i + 1..] {
            assert!(
                !key.name.eq_ignore_ascii_case(other.name),
                "{} is named twice",
                key.name
            );
        }
        let plain = PLAIN[usize::from(key.scan) - 1];
        assert_eq!(
            plain == 0,
            key.silent,
            "{}: _GetKey returns {plain:02X}, and the table says silent is {}",
            key.name,
            key.silent
        );
    }
}

#[test]
fn the_walks_keys_give_the_codes_the_os_table_has_for_them() {
    let letters = [("MATH", 0x9A), ("X^-1", 0x9D), ("SIN", 0x9E), ("X^2", 0xA2)];
    for (name, code) in letters {
        assert_eq!(
            ALPHA[usize::from(scan(name)) - 1],
            code,
            "{name} after ALPHA"
        );
    }
    let plain = [
        ("ENTER", 0x05),
        ("CLEAR", 0x09),
        ("DOWN", 0x04),
        ("LEFT", 0x02),
        ("RIGHT", 0x01),
        ("UP", 0x03),
        ("MODE", 0x45),
        ("DEL", 0x0A),
        ("F1", 0x49),
        ("F5", 0x44),
    ];
    for (name, code) in plain {
        assert_eq!(PLAIN[usize::from(scan(name)) - 1], code, "{name}");
    }
    assert_eq!(scan("F2"), scan("WINDOW"));
    assert_eq!(scan("MUL"), scan("*"));
    assert_eq!(scan("second"), scan("2nd"));
    assert_eq!(scan("1"), scan("one"));
    assert_eq!(scan("MATH"), scan("letter"));
    assert!(key_named("ALPHA").unwrap().silent && key_named("2ND").unwrap().silent);
}
