mod rig;

use mcexport::{OK, PROOF};
use rig::{A1I, A1I_STEPS, Rig, SRC, file_of, go, refused, text};

const OPEN_GOAL: &str = "the proof is not finished: 1 goal is open\n|- ( ps -> ph )";

/// The sum the calculator keeps: bytes 0 to 13 and the counted steps, the tail left out.
fn resum(bytes: &mut [u8]) {
    let end = 16 + 3 * count(bytes);
    let sum = bytes[..14]
        .iter()
        .chain(&bytes[16..end])
        .fold(0u16, |acc, &b| acc.wrapping_add(u16::from(b)));
    bytes[14..16].copy_from_slice(&sum.to_le_bytes());
}

fn count(bytes: &[u8]) -> usize {
    usize::from(u16::from_le_bytes([bytes[12], bytes[13]]))
}

fn length(bytes: usize, steps: usize) -> String {
    format!(
        "the AppVar has {bytes} bytes, but its header counts {steps} steps that need {}. It is damaged, save it from the calculator again",
        16 + 3 * steps
    )
}

/// The saved proof of a1i, 25 bytes: the header and three steps.
fn saved(rig: &Rig) -> Vec<u8> {
    let bytes = rig.saved("a1i", &A1I_STEPS);
    assert_eq!((bytes.len(), count(&bytes)), (25, 3));
    bytes
}

/// The saved bytes with `tail` after them, the sum left as saved.
fn open_form(rig: &Rig, len: usize) -> Vec<u8> {
    let mut bytes = saved(rig);
    let tail = [0xa5, 0x5a, 0x01, 0xa5, 0x83];
    bytes.extend((0..len - 25).map(|i| tail[i % tail.len()]));
    assert_eq!((bytes.len(), count(&bytes)), (len, 3));
    bytes
}

#[test]
fn the_counted_length_exports_the_statement_of_the_proof() {
    let rig = Rig::new(SRC);
    let bytes = saved(&rig);
    let ran = go(&rig, &file_of(&rig, "a1i", &bytes), &[]);
    assert_eq!(
        (ran.code, ran.out.as_str(), ran.err.as_str()),
        (OK, A1I, "")
    );
}

#[test]
fn bytes_after_the_counted_steps_up_to_304_are_not_read() {
    let rig = Rig::new(SRC);
    for len in [26, 27, 28, 100, 303, 304] {
        let bytes = open_form(&rig, len);
        assert_ne!(
            bytes[..14]
                .iter()
                .chain(&bytes[16..])
                .map(|&b| u32::from(b))
                .sum::<u32>() as u16,
            u16::from_le_bytes([bytes[14], bytes[15]]),
            "{len}: the sum covers the tail, so reading it would fail"
        );
        let ran = go(&rig, &file_of(&rig, "a1i", &bytes), &[]);
        assert_eq!(
            (ran.code, ran.out.as_str(), ran.err.as_str()),
            (OK, A1I, ""),
            "{len}"
        );
    }
}

#[test]
fn a_whole_extra_step_in_the_tail_is_not_replayed() {
    let rig = Rig::new(SRC);
    let mut bytes = saved(&rig);
    bytes.extend([0x80, 0x00, 0x00]);
    bytes.resize(304, 0xa5);
    assert_eq!((bytes.len(), count(&bytes)), (304, 3));
    let ran = go(&rig, &file_of(&rig, "a1i", &bytes), &[]);
    assert_eq!(
        (ran.code, ran.out.as_str(), ran.err.as_str()),
        (OK, A1I, "")
    );
    let out = rig.dir.join("tail.mm");
    let ran = go(&rig, &file_of(&rig, "a1i", &bytes), &["-o", &text(&out)]);
    assert_eq!((ran.code, ran.out.as_str()), (OK, ""));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), A1I);
}

#[test]
fn a_tail_byte_changed_exports_as_before() {
    let rig = Rig::new(SRC);
    let mut bytes = open_form(&rig, 304);
    for at in [25, 26, 200, 303] {
        let before = bytes[at];
        bytes[at] ^= 0xff;
        assert_ne!(bytes[at], before);
        let ran = go(&rig, &file_of(&rig, "a1i", &bytes), &[]);
        assert_eq!(
            (ran.code, ran.out.as_str(), ran.err.as_str()),
            (OK, A1I, "")
        );
    }
}

#[test]
fn one_byte_short_of_the_counted_steps_is_a_length_refusal() {
    let rig = Rig::new(SRC);
    let bytes = saved(&rig);
    let short = &bytes[..24];
    assert_eq!((short.len(), count(short)), (24, 3));
    let file = file_of(&rig, "a1i", short);
    refused(&rig, &file, PROOF, &length(24, 3));
}

#[test]
fn one_byte_over_304_is_a_length_refusal() {
    let rig = Rig::new(SRC);
    let bytes = open_form(&rig, 305);
    refused(&rig, &file_of(&rig, "a1i", &bytes), PROOF, &length(305, 3));
}

#[test]
fn a_count_the_bytes_cannot_hold_is_a_length_refusal() {
    let rig = Rig::new(SRC);
    for steps in [97u16, 0x0103, 0xffff] {
        let mut bytes = open_form(&rig, 304);
        bytes[12..14].copy_from_slice(&steps.to_le_bytes());
        assert_eq!((bytes.len(), count(&bytes)), (304, usize::from(steps)));
        let file = file_of(&rig, "a1i", &bytes);
        refused(&rig, &file, PROOF, &length(304, usize::from(steps)));
    }
}

#[test]
fn a_count_one_over_the_steps_is_read_as_a_step_and_fails_the_sum() {
    let rig = Rig::new(SRC);
    let mut bytes = open_form(&rig, 304);
    bytes[12] = 4;
    assert_eq!(count(&bytes), 4);
    let file = file_of(&rig, "a1i", &bytes);
    refused(
        &rig,
        &file,
        PROOF,
        "the AppVar's own checksum is wrong, so it is damaged; save it from the calculator again",
    );
}

#[test]
fn a_count_of_0_leaves_the_theorem_open() {
    let rig = Rig::new(SRC);
    let mut bytes = open_form(&rig, 304);
    bytes[12..14].copy_from_slice(&[0, 0]);
    resum(&mut bytes);
    assert_eq!((bytes.len(), count(&bytes)), (304, 0));
    refused(&rig, &file_of(&rig, "a1i", &bytes), PROOF, OPEN_GOAL);
}

#[test]
fn a_counted_step_damaged_in_the_long_form_fails_the_sum() {
    let rig = Rig::new(SRC);
    let mut bytes = open_form(&rig, 304);
    bytes[17] ^= 1;
    assert_eq!((bytes.len(), count(&bytes)), (304, 3));
    refused(
        &rig,
        &file_of(&rig, "a1i", &bytes),
        PROOF,
        "the AppVar's own checksum is wrong, so it is damaged; save it from the calculator again",
    );
}

#[test]
fn a_file_shorter_than_the_header_is_too_short() {
    let rig = Rig::new(SRC);
    let bytes = saved(&rig);
    let file = file_of(&rig, "a1i", &bytes[..15]);
    refused(
        &rig,
        &file,
        PROOF,
        "the AppVar's 15 bytes are too short to hold a saved proof's header",
    );
}
