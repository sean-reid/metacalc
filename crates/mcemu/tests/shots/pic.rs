//! Reading back the PNG the tool writes: 8-bit gray, stored deflate blocks, no row filters.

pub const INK: u8 = 0x14;
const GRID: u8 = 0xb4;
const PAPER: u8 = 0xc4;
const OUTSIDE: u8 = 0x55;
const MARGIN: usize = 2;
pub const WIDTH: usize = 96;
pub const HEIGHT: usize = 64;

fn be32(bytes: &[u8]) -> usize {
    u32::from_be_bytes(bytes[..4].try_into().unwrap()) as usize
}

/// The image of a PNG: its size and one gray byte a pixel, row by row.
pub fn decode(bytes: &[u8]) -> (usize, usize, Vec<u8>) {
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "the signature");
    let (mut at, mut size, mut zlib) = (8, None, Vec::new());
    let mut ended = false;
    while at < bytes.len() {
        let len = be32(&bytes[at..]);
        let kind = &bytes[at + 4..at + 8];
        let data = &bytes[at + 8..at + 8 + len];
        match kind {
            b"IHDR" => {
                assert_eq!(data[8..], [8, 0, 0, 0, 0], "8-bit gray, no interlace");
                size = Some((be32(data), be32(&data[4..])));
            }
            b"IDAT" => zlib.extend(data),
            b"IEND" => ended = true,
            other => panic!("chunk {other:?}"),
        }
        at += 12 + len;
    }
    assert!(ended && at == bytes.len(), "IEND ends the file");
    let (w, h) = size.expect("an IHDR");
    assert_eq!(zlib[..2], [0x78, 0x01], "the zlib header");
    let (mut raw, mut at) = (Vec::new(), 2);
    loop {
        assert_eq!(zlib[at] & 0b110, 0, "a stored deflate block");
        let last = zlib[at] & 1 == 1;
        let len = usize::from(u16::from_le_bytes([zlib[at + 1], zlib[at + 2]]));
        raw.extend(&zlib[at + 5..at + 5 + len]);
        at += 5 + len;
        if last {
            break;
        }
    }
    assert_eq!(raw.len(), (w + 1) * h, "one filter byte and w pixels a row");
    let mut gray = Vec::with_capacity(w * h);
    for row in raw.chunks(w + 1) {
        assert_eq!(row[0], 0, "no row filter");
        gray.extend(&row[1..]);
    }
    (w, h, gray)
}

/// The lit pixels of the screen in `bytes`, row by row, from a PNG at `scale` times the screen with
/// its border. Every block of `scale` by `scale` pixels is one screen pixel: all ink, or paper with
/// the grid on its first row and column from a scale of 4, or border.
pub fn screen(bytes: &[u8], scale: usize) -> Vec<bool> {
    let (w, h, gray) = decode(bytes);
    let (cols, rows) = (WIDTH + 2 * MARGIN, HEIGHT + 2 * MARGIN);
    assert_eq!(
        (w, h),
        (cols * scale, rows * scale),
        "the size at scale {scale}"
    );
    let mut lit = Vec::with_capacity(WIDTH * HEIGHT);
    for by in 0..rows {
        for bx in 0..cols {
            let block: Vec<u8> = (0..scale * scale)
                .map(|i| gray[(by * scale + i / scale) * w + bx * scale + i % scale])
                .collect();
            let inside =
                (MARGIN..MARGIN + WIDTH).contains(&bx) && (MARGIN..MARGIN + HEIGHT).contains(&by);
            let paper: Vec<u8> = (0..scale * scale)
                .map(|i| match scale >= 4 && (i % scale == 0 || i / scale == 0) {
                    true => GRID,
                    false => PAPER,
                })
                .collect();
            let is = |want: &[u8]| block == want;
            if !inside {
                assert!(
                    is(&[OUTSIDE].repeat(scale * scale)),
                    "border block {bx},{by}"
                );
            } else if is(&[INK].repeat(scale * scale)) {
                lit.push(true);
            } else {
                assert!(is(&paper), "block {bx},{by} is not one pixel: {block:02X?}");
                lit.push(false);
            }
        }
    }
    lit
}
