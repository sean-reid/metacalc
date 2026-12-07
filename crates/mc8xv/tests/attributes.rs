use mc8xv::{AppVar, parse, write_appvar, write_appvar_as};

const DATA: [u8; 5] = [0x4d, 0x43, 0x54, 0x50, 0x01];

/// Offsets in a file for a name of any length: the entries start at 55, the version byte is the
/// 14th of the entry (68) and the flag byte the 15th (69).
const VERSION_AT: usize = 68;
const FLAG_AT: usize = 69;

fn checksum(file: &[u8]) -> u16 {
    u16::from_le_bytes([file[file.len() - 2], file[file.len() - 1]])
}

#[test]
fn an_archived_file_parses_back_with_its_version_flag_and_data() {
    let file = write_appvar_as("MP0123", &DATA, 7, true).unwrap();
    assert_eq!(
        parse(&file),
        Ok(AppVar {
            name: "MP0123".into(),
            number: 0x0123,
            data: DATA.to_vec(),
            version: 7,
            archived: true,
        })
    );
}

#[test]
fn a_ram_file_with_a_version_parses_back_not_archived() {
    let file = write_appvar_as("MP0123", &DATA, 0xfe, false).unwrap();
    let var = parse(&file).unwrap();
    assert_eq!((var.version, var.archived), (0xfe, false));
}

#[test]
fn the_archived_file_differs_from_the_ram_file_at_the_version_flag_and_checksum() {
    let ram = write_appvar("MP0123", &DATA).unwrap();
    let archived = write_appvar_as("MP0123", &DATA, 7, true).unwrap();
    assert_eq!(ram.len(), archived.len());
    assert_eq!((ram[VERSION_AT], ram[FLAG_AT]), (0, 0x00));
    assert_eq!((archived[VERSION_AT], archived[FLAG_AT]), (7, 0x80));
    let body = ram.len() - 2;
    let differing: Vec<usize> = (0..body).filter(|&i| ram[i] != archived[i]).collect();
    assert_eq!(differing, [VERSION_AT, FLAG_AT]);
    assert_eq!(checksum(&archived), checksum(&ram) + 7 + 0x80);
}

#[test]
fn write_appvar_is_version_0_in_ram() {
    assert_eq!(
        write_appvar("MP0123", &DATA).unwrap(),
        write_appvar_as("MP0123", &DATA, 0, false).unwrap()
    );
}

#[test]
fn a_short_header_file_reads_as_version_0_not_archived() {
    let size = (DATA.len() as u16 + 2).to_le_bytes();
    let mut entry = vec![0x0b, 0x00, size[0], size[1], 0x15];
    entry.extend(b"MP0123\0\0");
    entry.extend(size);
    entry.extend((DATA.len() as u16).to_le_bytes());
    entry.extend(DATA);
    let mut file = write_appvar("MP0123", &DATA).unwrap();
    file.truncate(55);
    file[53..55].copy_from_slice(&(entry.len() as u16).to_le_bytes());
    file.extend(&entry);
    let sum = entry.iter().map(|&b| u32::from(b)).sum::<u32>() as u16;
    file.extend(sum.to_le_bytes());
    assert_eq!(
        parse(&file),
        Ok(AppVar {
            name: "MP0123".into(),
            number: 0x0123,
            data: DATA.to_vec(),
            version: 0,
            archived: false,
        })
    );
}
