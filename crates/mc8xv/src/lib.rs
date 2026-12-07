//! Reader and writer for the TI-83 Plus family variable file (`.8xv`) that holds one AppVar.
//!
//! ```text
//! 0   8 bytes   "**TI83F*"
//! 8   3 bytes   1Ah 0Ah and a product byte; it and the version byte of a 0Dh header take any value
//! 11  42 bytes  comment
//! 53  2 bytes   length of the entries
//! 55            the entries, here one:
//!       2 bytes   header length H: 0Bh, or 0Dh with the version and flag bytes
//!       2 bytes   size S of the variable's data
//!       1 byte    type, 15h for an AppVar
//!       8 bytes   name, NUL padded
//!       2 bytes   with 0Dh only: version, then flag (80h archived, 00h in RAM)
//!       2 bytes   S again
//!       S bytes   the AppVar's own size word n, then n bytes
//! end 2 bytes   sum of every byte of the entries, mod 65536
//! ```
//! All integers are little-endian. H counts the bytes from the type to the second S. The layout
//! is taken from the source of tilibs (libtifiles, files8x.cc).

use std::fmt;

const SIGNATURE: &[u8; 8] = b"**TI83F*";
const MARK: [u8; 2] = [0x1a, 0x0a];
const COMMENT_LEN: usize = 42;
const LENGTH_AT: usize = 53;
const ENTRIES_AT: usize = 55;
const SUM_LEN: usize = 2;
const SHORT_HEADER: usize = 0x0b;
const LONG_HEADER: usize = 0x0d;
const APPVAR: u8 = 0x15;
const ARCHIVED: u8 = 0x80;
const NAME_LEN: usize = 8;
const COMMENT: &[u8] = b"metacalc saved proof";

/// The smallest file: the header, the length word and the checksum, with no entry.
pub const MIN_FILE: usize = ENTRIES_AT + SUM_LEN;

/// What the file holds: the AppVar's name, the number in it, its bytes after the size word, and
/// the version byte and archive flag of its header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppVar {
    pub name: String,
    /// The four hex digits of the name `MPnnnn`.
    pub number: u16,
    pub data: Vec<u8>,
    /// The version byte of a 0Dh header, 0 for a 0Bh header.
    pub version: u8,
    /// Whether a 0Dh header flags the variable as archived, false for a 0Bh header.
    pub archived: bool,
}

/// Each way a file fails to be a variable file holding one proof's AppVar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileError {
    Short(usize),
    Signature,
    DataLength {
        stated: usize,
        actual: usize,
    },
    Checksum {
        stored: u16,
        computed: u16,
    },
    NoEntry,
    /// The entry's header runs past the entries.
    Truncated,
    HeaderLength(usize),
    Sizes {
        first: usize,
        second: usize,
    },
    EntryLength {
        stated: usize,
        available: usize,
    },
    More(usize),
    Type(u8),
    Flag(u8),
    Name(String),
    NoSizeWord(usize),
    SizeWord {
        word: usize,
        actual: usize,
    },
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileError::Short(n) => write!(
                f,
                "the file is {n} bytes, shorter than the {MIN_FILE} a variable file needs for its header and checksum"
            ),
            FileError::Signature => write!(
                f,
                "it is not a TI-83 Plus family variable file: it should start with **TI83F* and the bytes 1Ah 0Ah"
            ),
            FileError::DataLength { stated, actual } => write!(
                f,
                "the header gives {stated} bytes of entries but the file holds {actual} between the header and the checksum"
            ),
            FileError::Checksum { stored, computed } => write!(
                f,
                "the checksum is wrong: the file stores {stored:#06x} and its entries sum to {computed:#06x}"
            ),
            FileError::NoEntry => write!(f, "the file holds no variable"),
            FileError::Truncated => write!(
                f,
                "the variable's header runs past the entries the file declares"
            ),
            FileError::HeaderLength(n) => write!(
                f,
                "the variable header length is {n:#04x}, neither 0x0b nor 0x0d"
            ),
            FileError::Sizes { first, second } => write!(
                f,
                "the variable gives its size as {first} and then as {second}"
            ),
            FileError::EntryLength { stated, available } => write!(
                f,
                "the variable gives {stated} bytes of data but the entries hold {available} after its header"
            ),
            FileError::More(n) => write!(
                f,
                "the file holds more than one variable: {n} bytes follow the first; send the AppVar alone"
            ),
            FileError::Type(t) => write!(
                f,
                "the variable has type byte {t:#04x}, not 0x15, so it is not an AppVar"
            ),
            FileError::Flag(b) => write!(
                f,
                "the variable's flag byte is {b:#04x}, neither 0x00 (RAM) nor 0x80 (archive)"
            ),
            FileError::Name(name) => write!(
                f,
                "the variable is named \"{name}\", not MP and four upper-case hex digits, the theorem's number"
            ),
            FileError::NoSizeWord(n) => write!(
                f,
                "the variable holds {n} bytes, too few for the AppVar's own size word"
            ),
            FileError::SizeWord { word, actual } => write!(
                f,
                "the AppVar's size word says {word} bytes but {actual} follow it"
            ),
        }
    }
}

impl std::error::Error for FileError {}

/// Why `write_appvar` and `write_appvar_as` cannot make a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteError {
    /// The name is empty, not ASCII or over 8 bytes.
    Name,
    /// The entry does not fit the 16-bit length of the entries.
    TooLarge,
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WriteError::Name => write!(f, "a variable name is 1 to 8 ASCII bytes"),
            WriteError::TooLarge => write!(f, "the AppVar does not fit a variable file"),
        }
    }
}

impl std::error::Error for WriteError {}

fn word(bytes: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]))
}

fn sum(bytes: &[u8]) -> u16 {
    bytes
        .iter()
        .fold(0u16, |acc, &b| acc.wrapping_add(u16::from(b)))
}

fn shown(name: &[u8]) -> String {
    let end = name.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
    name[..end]
        .iter()
        .map(|&b| match b {
            0x20..=0x7e => char::from(b).to_string(),
            _ => format!("\\x{b:02x}"),
        })
        .collect()
}

/// The theorem's number from a name `MP` and four upper-case hex digits, NUL padded.
fn number_of(name: &[u8]) -> Option<u16> {
    let digits = name.strip_prefix(b"MP")?.get(..4)?;
    if name[6..].iter().any(|&b| b != 0)
        || !digits
            .iter()
            .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(b))
    {
        return None;
    }
    u16::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()
}

/// Reads a variable file holding one proof's AppVar. Every field is checked, in file order, the
/// checksum before the entry's own fields, except that the type is checked as soon as the header
/// length is known to be 0Bh or 0Dh, before the entry's lengths.
pub fn parse(file: &[u8]) -> Result<AppVar, FileError> {
    if file.len() < MIN_FILE {
        return Err(FileError::Short(file.len()));
    }
    if &file[..8] != SIGNATURE || file[8..10] != MARK {
        return Err(FileError::Signature);
    }
    let stated = word(file, LENGTH_AT);
    let actual = file.len() - MIN_FILE;
    if stated != actual {
        return Err(FileError::DataLength { stated, actual });
    }
    let entries = &file[ENTRIES_AT..ENTRIES_AT + stated];
    let stored = word(file, file.len() - SUM_LEN) as u16;
    let computed = sum(entries);
    if stored != computed {
        return Err(FileError::Checksum { stored, computed });
    }
    if entries.is_empty() {
        return Err(FileError::NoEntry);
    }
    if entries.len() < 2 {
        return Err(FileError::Truncated);
    }
    let header = word(entries, 0);
    if header != SHORT_HEADER && header != LONG_HEADER {
        return Err(FileError::HeaderLength(header));
    }
    if entries.get(4).is_some_and(|&kind| kind != APPVAR) {
        return Err(FileError::Type(entries[4]));
    }
    let data_at = 4 + header;
    if entries.len() < data_at {
        return Err(FileError::Truncated);
    }
    let (first, second) = (word(entries, 2), word(entries, data_at - 2));
    if first != second {
        return Err(FileError::Sizes { first, second });
    }
    let available = entries.len() - data_at;
    if first > available {
        return Err(FileError::EntryLength {
            stated: first,
            available,
        });
    }
    if first < available {
        return Err(FileError::More(available - first));
    }
    if header == LONG_HEADER && !matches!(entries[14], 0 | ARCHIVED) {
        return Err(FileError::Flag(entries[14]));
    }
    let name = &entries[5..5 + NAME_LEN];
    let number = number_of(name).ok_or_else(|| FileError::Name(shown(name)))?;
    let body = &entries[data_at..];
    if body.len() < 2 {
        return Err(FileError::NoSizeWord(body.len()));
    }
    let (size, data) = (word(body, 0), &body[2..]);
    if size != data.len() {
        return Err(FileError::SizeWord {
            word: size,
            actual: data.len(),
        });
    }
    let (version, archived) = if header == LONG_HEADER {
        (entries[13], entries[14] == ARCHIVED)
    } else {
        (0, false)
    };
    Ok(AppVar {
        name: shown(name),
        number,
        data: data.to_vec(),
        version,
        archived,
    })
}

/// Wraps AppVar bytes in a variable file in the 0Dh layout: header length 0Dh, version 0, RAM, the
/// comment `metacalc saved proof`. Tests and other tools use it to make such a file.
pub fn write_appvar(name: &str, data: &[u8]) -> Result<Vec<u8>, WriteError> {
    write_appvar_as(name, data, 0, false)
}

/// Like `write_appvar`, with the version byte of the header and the archive flag (80h archived,
/// 00h in RAM) the variable carries.
pub fn write_appvar_as(
    name: &str,
    data: &[u8],
    version: u8,
    archived: bool,
) -> Result<Vec<u8>, WriteError> {
    if name.is_empty() || name.len() > NAME_LEN || !name.is_ascii() {
        return Err(WriteError::Name);
    }
    let size = u16::try_from(data.len() + 2).map_err(|_| WriteError::TooLarge)?;
    let mut entry = Vec::with_capacity(data.len() + 19);
    entry.extend((LONG_HEADER as u16).to_le_bytes());
    entry.extend(size.to_le_bytes());
    entry.push(APPVAR);
    entry.extend(name.as_bytes());
    entry.extend(std::iter::repeat_n(0, NAME_LEN - name.len()));
    entry.extend([version, if archived { ARCHIVED } else { 0 }]);
    entry.extend(size.to_le_bytes());
    entry.extend((data.len() as u16).to_le_bytes());
    entry.extend(data);
    let length = u16::try_from(entry.len()).map_err(|_| WriteError::TooLarge)?;
    let mut file = Vec::with_capacity(MIN_FILE + entry.len());
    file.extend(SIGNATURE);
    file.extend(MARK);
    file.push(0);
    file.extend(COMMENT);
    file.extend(std::iter::repeat_n(0, COMMENT_LEN - COMMENT.len()));
    debug_assert_eq!(file.len(), LENGTH_AT);
    file.extend(length.to_le_bytes());
    file.extend(&entry);
    file.extend(sum(&entry).to_le_bytes());
    Ok(file)
}
