//! The interrupt state the blit and the row routines give back, and the stack they need.

use crate::masks::*;
use crate::support::*;

#[test]
fn a_blit_gives_back_the_interrupt_state_it_was_called_with_for_every_kind_of_mask() {
    let (_, b) = frames();
    for mask in [0xFF, 0x18, 0x00] {
        for on in [true, false] {
            let script = [
                Op::SetFrame(b.clone()),
                Op::SetVar(dirty_at(), mask),
                Op::SetVar(sent_at(), mask ^ 0xA5),
                Op::Interrupts(on),
                Op::Blit,
                Op::Iff,
                Op::Interrupts(false),
            ];
            let got = run(REAL, &script);
            assert_eq!(got.results.len(), 1);
            assert_eq!(got.results[0] & 0x04 != 0, on, "mask {mask:02X}, on {on}");
            assert_eq!(got.vars[usize::from(sent_at())], mask, "ui_sent");
            assert_eq!(writes(&got), expected(&b, mask), "the blit's writes");
        }
    }
}

/// The calls of the row routines the tests below make, with the rows each changes: nothing to do,
/// a count of 1, a clear, a shift each way, and ranges cut at row 7.
fn row_calls() -> Vec<(&'static str, Op, u8)> {
    let clear = |first, count| Op::ClearRows { first, count };
    let shift = |first, count, dir| Op::ShiftRows { first, count, dir };
    vec![
        ("clear of nothing", clear(2, 0), 0x00),
        ("clear off the end", clear(8, 3), 0x00),
        ("clear of one row", clear(3, 1), 0x08),
        ("clear of four", clear(1, 4), 0x1E),
        ("clear cut at row 7", clear(6, 5), 0xC0),
        ("shift of nothing", shift(2, 0, 0), 0x00),
        ("shift off the end", shift(8, 3, 1), 0x00),
        ("shift of one row", shift(3, 1, 0), 0x08),
        ("shift up", shift(1, 4, 0), 0x1E),
        ("shift down", shift(1, 4, 1), 0x1E),
        ("shift up cut at row 7", shift(6, 5, 0), 0xC0),
        ("shift down cut at row 7", shift(6, 5, 1), 0xC0),
    ]
}

/// A row routine's run on the noise frame with `ui_dirty` at `0x01`, and what it did: the rows whose
/// bytes changed and `ui_dirty`.
fn row_run(op: &Op, on: Option<bool>) -> (Outcome, u8) {
    let (a, _) = frames();
    let mut script = vec![Op::SetFrame(a.clone()), Op::SetVar(dirty_at(), 0x01)];
    if let Some(on) = on {
        script.push(Op::Interrupts(on));
    }
    script.push(op.clone());
    if on.is_some() {
        script.extend([Op::Iff, Op::Interrupts(false)]);
    }
    let got = run(REAL, &script);
    let changed = crate::marks::rows_changed(&a, &got.frame);
    (got, changed)
}

#[test]
fn the_row_routines_give_back_the_interrupt_state_they_were_called_with_and_do_their_work() {
    for (what, op, rows) in row_calls() {
        for on in [true, false] {
            let (got, changed) = row_run(&op, Some(on));
            assert_eq!(got.results.len(), 1, "{what}");
            assert_eq!(got.results[0] & 0x04 != 0, on, "{what}, on {on}");
            assert_eq!(changed, rows, "{what}, on {on}: the rows it changed");
            assert_eq!(
                got.vars[usize::from(dirty_at())],
                0x01 | rows,
                "{what}, on {on}: ui_dirty"
            );
        }
    }
}

#[test]
fn the_blit_and_the_row_routines_need_exactly_the_stack_their_headers_give() {
    let b = frames().1;
    let seeded = |op: Op| {
        vec![
            Op::SetFrame(b.clone()),
            Op::SetVar(dirty_at(), 0x18),
            Op::SetVar(sent_at(), 0xA5),
            op,
        ]
    };
    let blit = run(REAL, &seeded(Op::Blit));
    assert_eq!(blit.vars[usize::from(sent_at())], 0x18, "the blit ran");
    assert_eq!(writes(&blit), expected(&b, 0x18), "the blit's writes");
    assert_eq!(stack_depth(REAL, &seeded(Op::Blit)), 2, "ui_blit");
    for (what, op, rows) in row_calls() {
        let (got, changed) = row_run(&op, None);
        assert_eq!(changed, rows, "{what}: the rows it changed");
        assert_eq!(got.vars[usize::from(dirty_at())], 0x01 | rows, "{what}");
        let want = match (&op, rows) {
            (_, 0) => 4,
            (Op::ClearRows { .. }, _) => 6,
            (_, rows) if rows.count_ones() == 1 => 6,
            _ => 10,
        };
        assert_eq!(stack_depth(REAL, &seeded(op)), want, "{what}");
    }
    let mut deepest = std::collections::BTreeMap::new();
    for first in 0..9u8 {
        for count in 0..10u8 {
            let ops = [
                Op::ClearRows { first, count },
                Op::ShiftRows {
                    first,
                    count,
                    dir: 0,
                },
                Op::ShiftRows {
                    first,
                    count,
                    dir: 1,
                },
            ];
            for (kind, op) in ops.into_iter().enumerate() {
                *deepest
                    .entry((kind, stack_depth(REAL, &seeded(op))))
                    .or_insert(0usize) += 1;
            }
        }
    }
    assert_eq!(
        deepest.into_iter().collect::<Vec<_>>(),
        [
            ((0, 4), 18),
            ((0, 6), 72),
            ((1, 4), 18),
            ((1, 6), 16),
            ((1, 10), 56),
            ((2, 4), 18),
            ((2, 6), 16),
            ((2, 10), 56)
        ],
        "stack depth by routine (clear, shift up, shift down) over every first row and count"
    );
}
