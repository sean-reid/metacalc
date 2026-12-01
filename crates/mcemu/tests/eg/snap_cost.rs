use crate::rig::*;
use crate::snap::*;

/// A measured figure inside 2 percent of the pinned one.
fn within(what: &str, got: u32, want: u32) {
    let (g, w) = (u64::from(got) * 100, u64::from(want) * 100);
    assert!(
        g >= w * 98 / 100 && g <= w * 102 / 100,
        "{what}: {got} against {want}"
    );
}

const END_MARK: [u8; 4] = [0x3C; 4];

/// The save copies the session part to the copy region, to its last byte, and writes nothing else:
/// not the scratch, not the byte after the workspace.
#[test]
fn a_save_copies_the_session_part_to_the_copy_region_and_writes_nothing_else() {
    let fx = Fx::new();
    both_interrupt_states(|| {
        fx.run("t1", WS_ACROSS, |b, steps| {
            assert_eq!(press(b, &steps[..2], "two groups"), Pressed::Done);
            let (base, size) = (b.eg.base, k("EG_SNAP_SIZE"));
            let (snap, end) = (k("EG_SNAP"), k("EG_SIZE"));
            assert_eq!(snap + size, end, "the copy region ends the workspace");
            b.eg.rig.poke(base + snap as u16, &vec![0x6B; size]);
            b.eg.rig.poke(base + (size - 1) as u16, &[0xC3]);
            b.eg.rig.poke(base + end as u16, &END_MARK);
            let before = b.eg.workspace();
            assert_eq!(b.eg.save().status(), OK);
            let after = b.eg.workspace();
            let mut want = before[..size].to_vec();
            want[k("V_SNAP")] = 1;
            assert!(after[..size] == want[..], "the session part: only V_SNAP");
            assert!(after[size..snap] == before[size..snap], "the scratch");
            assert!(after[snap..] == before[..size], "the copy");
            assert_eq!(after[snap + size - 1], 0xC3, "the copy's last byte");
            assert_eq!(b.eg.rig.peek(base + end as u16, 4), END_MARK);
        });
    });
}

/// The restore puts the copy back over the session part and nothing else: the session was changed
/// since the save, the scratch, the copy and the byte after the workspace are as they were.
#[test]
fn a_restore_writes_the_session_part_and_nothing_else() {
    let fx = Fx::new();
    both_interrupt_states(|| {
        fx.run("t1", WS_ABOVE, |b, steps| {
            assert_eq!(press(b, &steps[..1], "a group"), Pressed::Done);
            assert_eq!(press(b, &steps[1..2], "the last group"), Pressed::Done);
            let (base, size) = (b.eg.base, k("EG_SNAP_SIZE"));
            let (snap, end) = (k("EG_SNAP"), k("EG_SIZE"));
            b.eg.rig.poke(base + end as u16, &END_MARK);
            let before = b.eg.workspace();
            assert!(
                before[..size] != before[snap..snap + size],
                "the session differs from the copy"
            );
            assert_eq!(b.eg.restore(b.log_at).status(), OK);
            let after = b.eg.workspace();
            let mut want = before[snap..snap + size].to_vec();
            want[k("V_SNAP")] = 0;
            assert!(after[..size] == want[..], "the session part is the copy");
            assert!(
                after[size..] == before[size..],
                "nothing past the session part"
            );
            assert_eq!(b.eg.rig.peek(base + end as u16, 4), END_MARK);
        });
    });
}

/// Costs on the stub ROM at 6 MHz. A save copies EG_SNAP_SIZE bytes whatever the session holds; a
/// restore costs that and the cut of the log, which grows with its steps and with the last group.
#[test]
fn what_a_save_and_a_restore_cost() {
    let fx = Fx::new();
    let size = k("EG_SNAP_SIZE");
    let (mut saves, mut small) = (Vec::new(), 0);
    fx.run("t1", WS_BELOW, |b, steps| {
        for step in &steps[..3] {
            saves.push(b.eg.save().tstates);
            assert_eq!(take(b, *step, true), OK);
        }
        let restored = b.eg.restore(b.log_at);
        assert_eq!(restored.status(), OK);
        small = restored.tstates;
    });
    println!("save {saves:?} T-states, {size} bytes copied; restore, 3 steps in the log, {small}");
    assert!(saves.iter().all(|&s| s == saves[0]), "{saves:?}");
    within("save", saves[0], 81_010);
    within("restore after 3 steps", small, 82_258);
    let mut worst = 0;
    fx.run("t1", WS_ABOVE, |b, steps| {
        assert_eq!(b.eg.save().status(), OK);
        assert_eq!(take(b, steps[0], true), OK);
        for _ in 1..EG_MAX_STEPS {
            assert_eq!(b.eg.log_append(b.log_at, 0, 0), OK);
        }
        let out = b.eg.restore(b.log_at);
        assert_eq!(out.status(), OK);
        assert_eq!(
            b.eg.log_bytes(b.log_at).len(),
            16,
            "the whole log was the group"
        );
        worst = out.tstates;
    });
    println!("restore, {EG_MAX_STEPS} steps in the log and all of them the group, {worst}");
    within("restore of 96 steps", worst, 100_649);
}

const EG_MAX_STEPS: usize = 96;
