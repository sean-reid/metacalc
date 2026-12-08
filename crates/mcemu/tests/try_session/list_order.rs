//! The order ts_list leaves its rows in, the cap of 32, a header across the end of a flash page, and the names and types it
//! passes over, each against the model on the stub OS and on the reference OS.

use crate::list_rig::*;
use crate::rig::*;
use crate::vars_rig::*;

fn damaged(n: usize, steps: u16) -> Plant {
    let mut p = sound(n, steps);
    p.bytes[4] = 3;
    p
}

fn changed(n: usize, steps: u16) -> Plant {
    let mut p = sound(n, steps);
    p.bytes[6] ^= 1;
    p
}

fn done(n: usize, steps: u16) -> Plant {
    let mut p = sound(n, steps);
    p.bytes[11] = 0xFE;
    p
}

/// The numbers of the rows, in order.
fn numbers(rows: &[[u8; 4]]) -> Vec<u16> {
    rows.iter()
        .map(|r| u16::from_le_bytes([r[0], r[1]]))
        .collect()
}

fn sixteen_made_in_a_mixed_order_come_out_sound_first_and_by_number(real: bool) {
    let order = [9, 2, 14, 5, 11, 1, 16, 7, 3, 13, 6, 15, 4, 10, 8, 12];
    let plants: Vec<Plant> = order
        .iter()
        .enumerate()
        .map(|(i, &k)| {
            let p = match i % 4 {
                0 => sound(k, (i % 5) as u16),
                1 => changed(k, 2),
                2 => damaged(k, 1),
                _ => done(k, 3),
            };
            if i % 3 == 0 { p.archived() } else { p }
        })
        .collect();
    let mut c = machine(real);
    let got = agrees(&mut c, real, &plants);
    let rows = &got.rows;
    assert_eq!((rows.len(), got.found), (16, 16));
    let made: Vec<u16> = plants.iter().map(|p| p.number).collect();
    assert_ne!(
        numbers(rows),
        made,
        "the order is not the order they were made in"
    );
    let state = |r: &[u8; 4]| r[2] & 3;
    let first_other = rows
        .iter()
        .position(|r| state(r) != 0)
        .expect("rows of every other state");
    assert!(rows[..first_other].iter().all(|r| state(r) == 0));
    assert!(rows[first_other..].iter().all(|r| state(r) != 0));
    let (sound_rows, other_rows) = (numbers(&rows[..first_other]), numbers(&rows[first_other..]));
    assert!(
        sound_rows.windows(2).all(|w| w[0] < w[1]),
        "the sound rows by number"
    );
    assert!(
        other_rows.windows(2).all(|w| w[0] < w[1]),
        "the others by number"
    );
    assert!(
        other_rows[0] < sound_rows[sound_rows.len() - 1],
        "a row of another state has a lower number than a sound one"
    );
    assert!(rows.iter().any(|r| r[2] & 4 != 0) && rows.iter().any(|r| r[2] & 8 != 0));
}

/// `total` proofs of th1 to th`total`, every fourth one damaged, made in `order`; the last of the order is dropped and none
/// of what is dropped was made last.
fn the_last_of_the_order_falls_off_whatever_the_order_they_were_made_in(real: bool) {
    for total in [33usize, 40] {
        let ascending: Vec<usize> = (2..=total).chain([1]).collect();
        let descending: Vec<usize> = (1..=total).rev().collect();
        let middle_out: Vec<usize> = (17..=total).chain((1..17).rev()).collect();
        for (name, order) in [
            ("ascending", ascending),
            ("descending", descending),
            ("middle out", middle_out),
        ] {
            let plants: Vec<Plant> = order
                .iter()
                .map(|&k| {
                    let p = if k % 4 == 0 {
                        damaged(k, 1)
                    } else {
                        sound(k, (k % 7) as u16)
                    };
                    if k % 5 == 0 { p.archived() } else { p }
                })
                .collect();
            let mut c = machine(real);
            plant_all(&mut c, real, &plants);
            let got = call(&mut c, false, false);
            let (listed, held) = model(&plants);
            assert_eq!(
                (listed.len(), held),
                (total, total),
                "{name} {total}: the model holds them all"
            );
            let kept = numbers(&got.rows);
            let dropped: Vec<u16> = listed[32..].iter().map(|l| l.number).collect();
            assert_eq!(
                got.rows,
                rows_of(&listed),
                "{name} {total}: the first 32 of the order"
            );
            assert_eq!(
                (got.rows.len(), usize::from(got.found)),
                (32, total),
                "{name} {total}"
            );
            assert_eq!(
                dropped.len(),
                total - 32,
                "{name} {total}: the rows dropped"
            );
            assert!(
                dropped.iter().all(|d| !kept.contains(d)),
                "{name} {total}: none of them is kept"
            );
            assert!(
                dropped.iter().all(|&d| d != plants.last().unwrap().number),
                "{name} {total}: the last one made is not dropped"
            );
            assert!(
                dropped
                    .iter()
                    .all(|&d| listed.iter().position(|l| l.number == d) >= Some(32)),
                "{name} {total}: they are the end of the order"
            );
        }
    }
}

/// A header that runs across the end of its page, the size word at each address near it, with the finished mark and the
/// checksum's last byte on the second page.
fn a_header_across_the_end_of_a_page_is_classified_from_both_pages(real: bool) {
    for size_word in [0x7FF6u16, 0x7FFE, 0x7FFF, 0x8000, 0x8004] {
        for (what, proof) in [
            ("finished", done(5, 3)),
            ("changed in its last checksum byte", {
                let mut p = sound(5, 3);
                p.bytes[8] ^= 1;
                p
            }),
        ] {
            let mut c = machine(real);
            let ram = sound(2, 1);
            plant_var(&mut c, real, &ram);
            crate::os_rig::archive_straddling(&mut c, real, &proof.name(), &proof.bytes, size_word);
            let got = call(&mut c, false, false);
            let proof = proof.archived();
            let (listed, held) = model(&[ram, proof]);
            assert_eq!(
                got.rows,
                rows_of(&listed),
                "{what}, size word at {size_word:04X}"
            );
            assert_eq!(
                usize::from(got.found),
                held,
                "{what}: the filler is not a proof"
            );
            assert_eq!(got.rows.len(), 2);
        }
    }
}

/// Makes the variable `name` of type `ty` holding `bytes`.
fn make_typed(c: &mut Caller, name: &str, ty: u8, bytes: &[u8]) {
    make(c, name, bytes.len(), 0);
    let (top, _, _, at) = entries(c)
        .pop()
        .expect("the variable just made is the last entry");
    c.m().load_ram(at + 2, bytes);
    c.m().load_ram(top, &[ty]);
}

fn names_that_are_not_proofs_and_other_types_leave_the_rows_and_the_count_as_they_were(real: bool) {
    let proofs = [sound(6, 2), damaged(3, 1), changed(9, 1), done(1, 4)];
    let mut quiet = machine(real);
    let without = agrees(&mut quiet, real, &proofs);
    let mut c = machine(real);
    let lower = format!("MP{:04x}", th(10));
    assert_ne!(
        lower,
        format!("MP{:04X}", th(10)),
        "a letter in the number makes the case differ"
    );
    for (i, p) in proofs.iter().enumerate() {
        plant_var(&mut c, real, p);
        let good = sound(11 + i, 2);
        match i {
            0 => make_typed(&mut c, &format!("MP{:04X}", good.number), 0x05, &good.bytes),
            1 => make_typed(&mut c, &format!("MP{:04X}", good.number), 0x01, &good.bytes),
            2 => make_typed(&mut c, &lower, 0x15, &sound(10, 2).bytes),
            _ => make_typed(&mut c, "MPG00A", 0x15, &good.bytes),
        }
    }
    for (name, ty) in [
        ("MP000", 0x15),
        ("MP00000", 0x15),
        ("MQ0001", 0x15),
        ("MP0019", 0x06),
    ] {
        make_typed(&mut c, name, ty, &sound(12, 1).bytes);
    }
    let with = call(&mut c, false, false);
    assert_eq!(
        with.rows, without.rows,
        "the rows with the other names in the table"
    );
    assert_eq!((with.found, with.rows.len()), (4, 4), "four proofs");
    assert_eq!(with.rows, rows_of(&model(&proofs).0));
}

twin!(
    sixteen_made_in_a_mixed_order_come_out_sound_first_on_the_stub,
    on_the_reference_os_sixteen_made_in_a_mixed_order_come_out_sound_first,
    sixteen_made_in_a_mixed_order_come_out_sound_first_and_by_number
);
twin!(
    the_last_of_the_order_falls_off_whatever_the_order_they_were_made_in_on_the_stub,
    on_the_reference_os_the_last_of_the_order_falls_off,
    the_last_of_the_order_falls_off_whatever_the_order_they_were_made_in
);
twin!(
    a_header_across_the_end_of_a_page_is_classified_on_the_stub,
    on_the_reference_os_a_header_across_the_end_of_a_page_is_classified,
    a_header_across_the_end_of_a_page_is_classified_from_both_pages
);
twin!(
    other_names_and_types_change_nothing_on_the_stub,
    on_the_reference_os_other_names_and_types_change_nothing,
    names_that_are_not_proofs_and_other_types_leave_the_rows_and_the_count_as_they_were
);
