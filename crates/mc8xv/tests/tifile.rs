use mc8xv::{AppVar, FileError, WriteError, parse, write_appvar};

/// A hand-built file in the 0Dh layout: a 28-byte saved proof of theorem 06AFh.
const SHORT: [u8; 104] = [
    0x2a, 0x2a, 0x54, 0x49, 0x38, 0x33, 0x46, 0x2a, 0x1a, 0x0a, 0x00, 0x6d, 0x65, 0x74, 0x61, 0x63,
    0x61, 0x6c, 0x63, 0x20, 0x73, 0x61, 0x76, 0x65, 0x64, 0x20, 0x70, 0x72, 0x6f, 0x6f, 0x66, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x2f, 0x00, 0x0d, 0x00, 0x1e, 0x00, 0x15, 0x4d, 0x50, 0x30, 0x36,
    0x41, 0x46, 0x00, 0x00, 0x00, 0x00, 0x1e, 0x00, 0x1c, 0x00, 0x4d, 0x43, 0x54, 0x50, 0x01, 0xfe,
    0x8b, 0x54, 0x85, 0xaf, 0x06, 0xff, 0x04, 0x00, 0x3d, 0x09, 0x80, 0xb4, 0x01, 0x81, 0x00, 0x40,
    0x82, 0x01, 0x40, 0x83, 0xac, 0x06, 0x87, 0x0b,
];

/// The AppVar's 28 bytes after its size word.
const SHORT_DATA: [u8; 28] = [
    0x4d, 0x43, 0x54, 0x50, 0x01, 0xfe, 0x8b, 0x54, 0x85, 0xaf, 0x06, 0xff, 0x04, 0x00, 0x3d, 0x09,
    0x80, 0xb4, 0x01, 0x81, 0x00, 0x40, 0x82, 0x01, 0x40, 0x83, 0xac, 0x06,
];

/// The header and first entry header of D84PSE1.8xv, which a program built on tilibs wrote from a
/// TI-84 Plus SE, with the sizes of a 4-byte body in place of the dump's 16384.
const DUMP: [u8; 80] = [
    0x2a, 0x2a, 0x54, 0x49, 0x38, 0x33, 0x46, 0x2a, 0x1a, 0x0a, 0x00, 0x53, 0x69, 0x6e, 0x67, 0x6c,
    0x65, 0x20, 0x66, 0x69, 0x6c, 0x65, 0x20, 0x64, 0x61, 0x74, 0x65, 0x64, 0x20, 0x54, 0x75, 0x65,
    0x20, 0x4e, 0x6f, 0x76, 0x20, 0x31, 0x37, 0x20, 0x31, 0x39, 0x3a, 0x34, 0x37, 0x3a, 0x35, 0x30,
    0x20, 0x32, 0x30, 0x00, 0x00, 0x17, 0x00, 0x0d, 0x00, 0x06, 0x00, 0x15, 0x44, 0x38, 0x34, 0x50,
    0x53, 0x45, 0x31, 0x00, 0x00, 0x00, 0x06, 0x00, 0x04, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x02,
];

fn sum(bytes: &[u8]) -> u32 {
    bytes.iter().map(|&b| u32::from(b)).sum()
}

/// The fields of one entry, each settable on its own.
#[derive(Clone)]
struct Entry {
    header: u16,
    first: u16,
    kind: u8,
    name: [u8; 8],
    version: u8,
    flag: u8,
    second: u16,
    body: Vec<u8>,
}

impl Entry {
    /// A well-formed entry whose AppVar holds `data`, named MP0001.
    fn valid(data: &[u8]) -> Entry {
        let size = data.len() as u16 + 2;
        let mut body = (data.len() as u16).to_le_bytes().to_vec();
        body.extend(data);
        Entry {
            header: 0x0d,
            first: size,
            kind: 0x15,
            name: *b"MP0001\0\0",
            version: 0,
            flag: 0,
            second: size,
            body,
        }
    }

    fn bytes(&self) -> Vec<u8> {
        let mut out = self.header.to_le_bytes().to_vec();
        out.extend(self.first.to_le_bytes());
        out.push(self.kind);
        out.extend(self.name);
        if self.header != 0x0b {
            out.extend([self.version, self.flag]);
        }
        out.extend(self.second.to_le_bytes());
        out.extend(&self.body);
        out
    }
}

/// A file around `entries`: the signature, a comment, the entries' length and their checksum, as
/// the format states them and not as the crate's writer makes them.
fn file(entries: &[u8]) -> Vec<u8> {
    let mut out = b"**TI83F*\x1a\x0a\x00".to_vec();
    out.extend(b"a comment".iter().chain(&[0u8; 33]));
    assert_eq!(out.len(), 53);
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend(entries);
    out.extend((sum(entries) as u16).to_le_bytes());
    out
}

fn refused(bytes: &[u8]) -> String {
    match parse(bytes) {
        Err(e) => e.to_string(),
        Ok(found) => panic!("the file parsed: {found:?}"),
    }
}

fn fault(bytes: &[u8]) -> FileError {
    parse(bytes).expect_err("the file is refused")
}

fn entry_fault(entry: &Entry) -> FileError {
    fault(&file(&entry.bytes()))
}

#[test]
fn the_hand_built_file_parses_to_its_name_number_and_bytes() {
    assert_eq!(
        parse(&SHORT),
        Ok(AppVar {
            name: "MP06AF".into(),
            number: 0x06af,
            data: SHORT_DATA.to_vec(),
            version: 0,
            archived: false,
        })
    );
    assert_eq!(sum(&SHORT[55..102]) & 0xffff, 0x0b87);
}

#[test]
fn the_entry_header_of_a_dump_is_read_up_to_the_name() {
    assert_eq!(sum(&DUMP[55..78]), 0x205);
    assert_eq!(
        fault(&DUMP),
        FileError::Name("D84PSE1".into()),
        "every field before the name passed"
    );
    assert_eq!(
        refused(&DUMP),
        "the variable is named \"D84PSE1\", not MP and four upper-case hex digits, the theorem's number"
    );
    let mut renamed = DUMP;
    renamed[60..68].copy_from_slice(b"MP0001\0\0");
    let sum = (sum(&renamed[55..78]) as u16).to_le_bytes();
    renamed[78..80].copy_from_slice(&sum);
    assert_eq!(
        parse(&renamed),
        Ok(AppVar {
            name: "MP0001".into(),
            number: 1,
            data: vec![1, 2, 3, 4],
            version: 0,
            archived: false,
        })
    );
}

#[test]
fn the_writer_makes_the_stated_bytes_for_the_same_proof() {
    assert_eq!(write_appvar("MP06AF", &SHORT_DATA).unwrap(), SHORT);
}

#[test]
fn the_goal_byte_of_a_saved_proof_comes_through_whole() {
    for mark in [0xfe, 0xff, 0x05] {
        let mut data = SHORT_DATA;
        data[11] = mark;
        let file = write_appvar("MP06AF", &data).unwrap();
        let at = file.windows(4).position(|w| w == b"MCTP").unwrap();
        assert_eq!(file[at + 11], mark);
        assert_eq!(parse(&file).unwrap().data[11], mark);
    }
}

#[test]
fn what_the_writer_makes_parses_back() {
    for name in ["MP0000", "MPFFFF", "MP12AB"] {
        let data = [7u8, 0, 255];
        let wrapped = write_appvar(name, &data).unwrap();
        let found = parse(&wrapped).unwrap();
        assert_eq!(found.name, name);
        assert_eq!(found.number, u16::from_str_radix(&name[2..], 16).unwrap());
        assert_eq!(found.data, data);
    }
    let empty = parse(&write_appvar("MP0001", &[]).unwrap()).unwrap();
    assert_eq!(empty.data, Vec::<u8>::new());
}

#[test]
fn the_writer_refuses_a_name_it_cannot_write_and_an_entry_that_does_not_fit() {
    for name in ["", "NINECHARS", "MP\u{e9}001"] {
        assert_eq!(write_appvar(name, &[1]), Err(WriteError::Name), "{name:?}");
    }
    assert!(write_appvar("EIGHTCHR", &[1]).is_ok());
    // the entries are n + 19 bytes and their length is 16 bits
    let fits = vec![0u8; 65516];
    let wrapped = write_appvar("MP0001", &fits).unwrap();
    assert_eq!(wrapped.len(), 57 + 65535);
    assert_eq!(parse(&wrapped).unwrap().data.len(), 65516);
    assert_eq!(
        write_appvar("MP0001", &vec![0u8; 65517]),
        Err(WriteError::TooLarge)
    );
}

#[test]
fn a_file_shorter_than_its_header_and_checksum_is_refused() {
    let exact = file(&[]);
    assert_eq!(exact.len(), 57);
    assert_eq!(fault(&exact), FileError::NoEntry, "57 bytes read as a file");
    assert_eq!(
        refused(&exact[..56]),
        "the file is 56 bytes, shorter than the 57 a variable file needs for its header and checksum"
    );
    assert_eq!(fault(&exact[..56]), FileError::Short(56));
    assert_eq!(fault(&[]), FileError::Short(0));
    let mut over = exact.clone();
    over.push(0);
    assert_eq!(
        fault(&over),
        FileError::DataLength {
            stated: 0,
            actual: 1
        }
    );
}

#[test]
fn a_wrong_signature_is_refused() {
    let good = file(&Entry::valid(&[1]).bytes());
    assert!(parse(&good).is_ok());
    let message = "it is not a TI-83 Plus family variable file: it should start with **TI83F* and the bytes 1Ah 0Ah";
    for (at, byte) in [(0, b'x'), (7, b'+'), (8, 0x1b), (9, 0x0b)] {
        let mut bad = good.clone();
        bad[at] = byte;
        assert_eq!(refused(&bad), message, "byte {at}");
    }
    let mut other = good.clone();
    other[..8].copy_from_slice(b"**TI85**");
    assert_eq!(refused(&other), message);
    let mut product = good.clone();
    product[10] = 0x23;
    assert!(parse(&product).is_ok(), "the product byte is not checked");
}

#[test]
fn the_length_of_the_entries_must_equal_what_the_file_holds() {
    let good = file(&Entry::valid(&[1, 2, 3]).bytes());
    let actual = good.len() - 57;
    assert_eq!(actual, 22);
    assert!(parse(&good).is_ok());
    let stated = |extra: i32| {
        let mut bad = good.clone();
        let word = (actual as i32 + extra) as u16;
        bad[53..55].copy_from_slice(&word.to_le_bytes());
        bad
    };
    assert_eq!(
        refused(&stated(-1)),
        "the header gives 21 bytes of entries but the file holds 22 between the header and the checksum"
    );
    assert_eq!(
        fault(&stated(1)),
        FileError::DataLength {
            stated: 23,
            actual: 22
        }
    );
    assert_eq!(parse(&stated(0)), parse(&good));
    let mut short = good.clone();
    short.pop();
    assert_eq!(
        fault(&short),
        FileError::DataLength {
            stated: 22,
            actual: 21
        }
    );
    let mut long = good.clone();
    long.push(0);
    assert_eq!(
        fault(&long),
        FileError::DataLength {
            stated: 22,
            actual: 23
        }
    );
}

#[test]
fn a_wrong_checksum_gives_both_values() {
    let good = file(&Entry::valid(&[1, 2, 3]).bytes());
    let computed = sum(&good[55..77]) as u16;
    for stored in [computed.wrapping_sub(1), computed.wrapping_add(1), 0] {
        let mut bad = good.clone();
        bad[77..79].copy_from_slice(&stored.to_le_bytes());
        assert_ne!(stored, computed);
        assert_eq!(
            refused(&bad),
            format!(
                "the checksum is wrong: the file stores {stored:#06x} and its entries sum to {computed:#06x}"
            )
        );
    }
}

#[test]
fn the_checksum_wraps_at_16_bits() {
    let entry = Entry::valid(&[0xff; 300]);
    let total = sum(&entry.bytes());
    assert!(total > 0xffff, "{total}");
    let good = file(&entry.bytes());
    assert_eq!(parse(&good).unwrap().data.len(), 300);
    let mut bad = good.clone();
    let at = bad.len() - 2;
    bad[at..].copy_from_slice(&total.to_le_bytes()[..2]);
    assert!(parse(&bad).is_ok());
    bad[at..].copy_from_slice(&(total as u16).wrapping_add(1).to_le_bytes());
    assert!(matches!(fault(&bad), FileError::Checksum { .. }));
}

#[test]
fn a_file_with_no_variable_is_refused() {
    assert_eq!(refused(&file(&[])), "the file holds no variable");
}

#[test]
fn a_header_cut_short_is_refused_at_one_byte_short_and_read_at_exact() {
    let message = "the variable's header runs past the entries the file declares";
    let entry = Entry {
        first: 0,
        second: 0,
        body: Vec::new(),
        ..Entry::valid(&[])
    }
    .bytes();
    assert_eq!(entry.len(), 17);
    assert_eq!(fault(&file(&entry)), FileError::NoSizeWord(0));
    assert_eq!(refused(&file(&entry[..16])), message);
    assert_eq!(refused(&file(&entry[..2])), message);
    assert_eq!(refused(&file(&entry[..1])), message);
    let short = Entry {
        header: 0x0b,
        first: 0,
        second: 0,
        body: Vec::new(),
        ..Entry::valid(&[])
    }
    .bytes();
    assert_eq!(short.len(), 15);
    assert_eq!(fault(&file(&short)), FileError::NoSizeWord(0));
    assert_eq!(refused(&file(&short[..14])), message);
}

#[test]
fn a_header_length_that_is_neither_0b_nor_0d_is_refused() {
    for header in [0x0a, 0x0c, 0x0e, 0x00, 0xffff] {
        let entry = Entry {
            header,
            ..Entry::valid(&[1])
        };
        assert_eq!(
            refused(&file(&entry.bytes())),
            format!("the variable header length is {header:#04x}, neither 0x0b nor 0x0d")
        );
    }
}

#[test]
fn the_two_sizes_of_the_entry_must_agree() {
    let good = Entry::valid(&[1, 2, 3]);
    assert_eq!((good.first, good.second), (5, 5));
    assert!(parse(&file(&good.bytes())).is_ok());
    for second in [4, 6] {
        let bad = Entry {
            second,
            ..good.clone()
        };
        assert_eq!(
            refused(&file(&bad.bytes())),
            format!("the variable gives its size as 5 and then as {second}")
        );
    }
    let bad = Entry {
        first: 6,
        ..good.clone()
    };
    assert_eq!(
        entry_fault(&bad),
        FileError::Sizes {
            first: 6,
            second: 5
        }
    );
}

#[test]
fn the_size_of_the_entry_must_equal_what_follows_its_header() {
    let good = Entry::valid(&[1, 2, 3]);
    assert_eq!(good.body.len(), 5);
    assert!(parse(&file(&good.bytes())).is_ok());
    let long = Entry {
        first: 6,
        second: 6,
        ..good.clone()
    };
    assert_eq!(
        refused(&file(&long.bytes())),
        "the variable gives 6 bytes of data but the entries hold 5 after its header"
    );
    let short = Entry {
        first: 4,
        second: 4,
        ..good.clone()
    };
    assert_eq!(entry_fault(&short), FileError::More(1));
    assert_eq!(
        refused(&file(&short.bytes())),
        "the file holds more than one variable: 1 bytes follow the first; send the AppVar alone"
    );
}

#[test]
fn a_second_variable_is_refused() {
    let one = Entry::valid(&[1, 2, 3]).bytes();
    let mut two = one.clone();
    two.extend(&one);
    assert_eq!(fault(&file(&two)), FileError::More(one.len()));
    let mut programs = Entry {
        kind: 0x05,
        ..Entry::valid(&[1])
    }
    .bytes();
    programs.extend(&one);
    assert_eq!(fault(&file(&programs)), FileError::Type(0x05));
}

#[test]
fn a_type_that_is_not_an_appvar_is_named() {
    for kind in [0x05u8, 0x06, 0x14, 0x16, 0x24, 0x00] {
        let entry = Entry {
            kind,
            ..Entry::valid(&[1])
        };
        assert_eq!(
            refused(&file(&entry.bytes())),
            format!("the variable has type byte {kind:#04x}, not 0x15, so it is not an AppVar")
        );
    }
}

#[test]
fn the_flag_byte_is_ram_or_archive() {
    for flag in [0x00, 0x80] {
        let entry = Entry {
            flag,
            ..Entry::valid(&[9])
        };
        assert_eq!(parse(&file(&entry.bytes())).unwrap().data, [9], "{flag:#x}");
    }
    for flag in [0x01, 0x40, 0x81, 0xff] {
        let entry = Entry {
            flag,
            ..Entry::valid(&[9])
        };
        assert_eq!(
            refused(&file(&entry.bytes())),
            format!(
                "the variable's flag byte is {flag:#04x}, neither 0x00 (RAM) nor 0x80 (archive)"
            )
        );
    }
}

#[test]
fn the_version_byte_and_the_short_header_are_accepted() {
    for version in 0..=255 {
        let versioned = Entry {
            version,
            ..Entry::valid(&[9])
        };
        assert_eq!(parse(&file(&versioned.bytes())).unwrap().data, [9]);
    }
    let short = Entry {
        header: 0x0b,
        ..Entry::valid(&[9, 8])
    };
    let found = parse(&file(&short.bytes())).unwrap();
    assert_eq!((found.number, found.data), (1, vec![9, 8]));
}

#[test]
fn a_name_that_is_not_mp_and_four_upper_case_hex_digits_is_refused() {
    let named = |name: &[u8; 8]| {
        let entry = Entry {
            name: *name,
            ..Entry::valid(&[1])
        };
        file(&entry.bytes())
    };
    assert_eq!(parse(&named(b"MP0001\0\0")).unwrap().number, 1);
    assert_eq!(parse(&named(b"MPABCD\0\0")).unwrap().number, 0xabcd);
    let cases: [(&[u8; 8], &str); 9] = [
        (b"D84PSE1\0", "D84PSE1"),
        (b"mp0001\0\0", "mp0001"),
        (b"MP00a1\0\0", "MP00a1"),
        (b"MP000G\0\0", "MP000G"),
        (b"MP001\0\0\0", "MP001"),
        (b"MP00012\0", "MP00012"),
        (b"MP0001 \0", "MP0001 "),
        (b"MP\0\0\0\0\0\0", "MP"),
        (b"\0\0\0\0\0\0\0\0", ""),
    ];
    for (name, shown) in cases {
        assert_eq!(
            refused(&named(name)),
            format!(
                "the variable is named \"{shown}\", not MP and four upper-case hex digits, the theorem's number"
            )
        );
    }
    assert_eq!(
        refused(&named(b"MP0001\0Z")),
        "the variable is named \"MP0001\\x00Z\", not MP and four upper-case hex digits, the theorem's number"
    );
}

#[test]
fn the_appvars_own_size_word_must_equal_the_bytes_after_it() {
    let good = Entry::valid(&[1, 2, 3]);
    assert_eq!(good.body[..2], [3, 0]);
    assert!(parse(&file(&good.bytes())).is_ok());
    for word in [2u8, 4] {
        let mut bad = good.clone();
        bad.body[0] = word;
        assert_eq!(
            refused(&file(&bad.bytes())),
            format!("the AppVar's size word says {word} bytes but 3 follow it")
        );
    }
    let tiny = Entry {
        first: 1,
        second: 1,
        body: vec![0],
        ..good.clone()
    };
    assert_eq!(
        refused(&file(&tiny.bytes())),
        "the variable holds 1 bytes, too few for the AppVar's own size word"
    );
    let exact = Entry {
        first: 2,
        second: 2,
        body: vec![0, 0],
        ..good
    };
    assert_eq!(parse(&file(&exact.bytes())).unwrap().data, Vec::<u8>::new());
}

#[test]
fn faults_are_reported_in_file_order_with_the_checksum_before_the_entry() {
    let mut entry = Entry {
        kind: 0x06,
        ..Entry::valid(&[1, 2, 3])
    };
    let mut bytes = file(&entry.bytes());
    assert_eq!(fault(&bytes), FileError::Type(0x06));
    let at = bytes.len() - 2;
    bytes[at] ^= 1;
    assert!(matches!(fault(&bytes), FileError::Checksum { .. }));
    entry.second = 9;
    assert_eq!(entry_fault(&entry), FileError::Type(0x06));
    entry.second = 5;
    entry.kind = 0x15;
    entry.second = 9;
    let mut bytes = file(&entry.bytes());
    bytes[0] = b'x';
    assert_eq!(fault(&bytes), FileError::Signature);
}

#[test]
fn the_type_is_checked_as_soon_as_the_header_length_is_known() {
    let wrong = |header, first, second, body: &[u8]| Entry {
        header,
        kind: 0x06,
        first,
        second,
        body: body.to_vec(),
        ..Entry::valid(&[1, 2, 3])
    };
    for header in [0x0b, 0x0d] {
        let cases = [
            ("the sizes disagree", wrong(header, 3, 9, &[1, 0, 7])),
            (
                "the size runs past the entries",
                wrong(header, 9, 9, &[1, 0, 7]),
            ),
            ("bytes follow the size", wrong(header, 1, 1, &[1, 0, 7])),
        ];
        for (what, entry) in cases {
            let right = Entry {
                kind: 0x15,
                ..entry.clone()
            };
            assert!(
                matches!(
                    entry_fault(&right),
                    FileError::Sizes { .. } | FileError::EntryLength { .. } | FileError::More(_)
                ),
                "{what}: the length fault is there without the type"
            );
            assert_eq!(entry_fault(&entry), FileError::Type(0x06), "{what}");
        }
    }
    let odd = wrong(0x0c, 3, 9, &[1, 0, 7]);
    assert_eq!(entry_fault(&odd), FileError::HeaderLength(0x0c));
}
