//! Goals whose arguments are written in the long forms: a variable past number 126 (a two byte
//! node in its entry) and a step number of 240 or more (two bytes in the proof), built as the host
//! builds them, and a two byte step number cut by the end of its run.

use crate::goal::*;
use crate::goalfaults::*;
use crate::host::mirror;
use crate::proofs::*;
use crate::rig::*;
use crate::statement::Context;
use mcpack::library::decode;

/// The base, `count` variables a statement each, and for each of the variables 126, 127 and 128
/// (the names `v123`, `v124` and `v125`, after p, q and r) a theorem whose goal by replacement,
/// ax-1 over that variable twice, has an entry of that variable.
fn variables_source(count: usize) -> String {
    let mut src = String::from(BASE);
    src += &format!(
        "$v {} $.\n",
        (0..count)
            .map(|k| format!("v{k}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    for k in 0..count {
        src += &format!("f{k} $f wff v{k} $.\nx{k} $a |- v{k} $.\n");
    }
    for k in [123, 124, 125] {
        let v = format!("v{k}");
        let hyp = format!("|- ( ( {v} -> ( {v} -> {v} ) ) -> {v} )");
        src += &theorem(
            &format!("t{k}"),
            &[("h", &hyp)],
            &format!("|- {v}"),
            &["wi", "ax-1", "ax-mp"],
            &[
                Num(0),
                Num(0),
                Num(0),
                Num(2),
                Num(2),
                Num(0),
                Num(0),
                Num(0),
                Num(3),
                Num(1),
                Num(4),
            ],
        );
    }
    src
}

#[test]
fn a_variable_leaf_of_number_126_127_and_128_is_built_as_the_host_builds_it() {
    let bytes = packed(&variables_source(130));
    let library = decode(&bytes).unwrap();
    let ctx = Context::new(&library);
    let nc = library.constants.len();
    for (name, number) in [("v123", 126), ("v124", 127), ("v125", 128)] {
        assert_eq!(ctx.id_of(name) - nc, number, "{name}'s number");
    }
    let got = sweep(&bytes, 1);
    println!("{got:?}");
    let want = crate::goal::Counts {
        goals: 9,
        replaced: 3,
        hypotheses: 3,
        roots: 3,
        units: 12,
        most_units: 2,
        cut_builds: 30,
        continues: 3,
    };
    assert_eq!(got, want);
}

/// The base, a syntax axiom wk of no hypothesis, and a theorem whose proof saves wk 240 times and
/// whose goal by replacement is ax-1 over the last saved entry twice: a step number of 244, which
/// the proof writes in two bytes.
fn references_source() -> String {
    let mut src = String::from(BASE);
    src += "$c k $.\nwk $a wff k $.\n";
    let s = 1 + 4 + 239;
    let mut proof = vec![Num(4)];
    proof.extend(std::iter::repeat_n(Save, 240));
    proof.extend([
        Num(s),
        Num(s),
        Num(1),
        Num(1),
        Num(s),
        Num(s),
        Num(s),
        Num(2),
        Num(0),
        Num(3),
    ]);
    src += &theorem(
        "wide",
        &[("h0", "|- ( ( k -> ( k -> k ) ) -> k )")],
        "|- k",
        &["wi", "ax-1", "ax-mp", "wk"],
        &proof,
    );
    src
}

#[test]
fn a_step_number_of_two_bytes_in_a_goals_run_is_built_as_the_host_builds_it() {
    let bytes = packed(&references_source());
    let n = number_of(&bytes, "wide") as usize;
    let l = layout(&bytes, n);
    assert_eq!(l.nrefs, 4);
    let proof = &bytes[l.proof..l.proof + l.plen];
    assert!(proof.contains(&0xF0), "a two byte number in the proof");
    let got = sweep(&bytes, 1);
    println!("{got:?}");
    let want = crate::goal::Counts {
        goals: 3,
        replaced: 1,
        hypotheses: 1,
        roots: 1,
        units: 484,
        most_units: 482,
        cut_builds: 13,
        continues: 882,
    };
    assert_eq!(got, want);
}

#[test]
fn a_two_byte_step_number_whose_second_byte_is_the_end_of_its_run_is_refused_as_a_bad_step() {
    let clean = packed(&references_source());
    let library = decode(&clean).unwrap();
    let n = number_of(&clean, "wide") as usize;
    let table = mirror(&library, &clean, n).unwrap();
    let ax1 = number_of(&clean, "ax-1");
    let g = table
        .rows
        .iter()
        .position(|r| r.by == ax1)
        .expect("the goal that applies ax-1");
    let row = &table.rows[g];
    assert_eq!(row.fend - row.begin, 4, "two numbers of two bytes");
    let l = layout(&clean, n);
    let proof_at = 0x8000 | (l.proof & 0x3FFF) as u16;
    let last = l.proof + usize::from(row.fend - 1 - proof_at);
    assert_eq!(clean[last - 1], 0xF0, "the first byte of the last number");
    for (end, want, what) in [
        (row.fend - 1, 60, "the second byte is the end"),
        (row.fend, SAVED_NO, "the second byte is inside the run"),
    ] {
        let mut rig = walked(&clean, n);
        rig.load(&edited(&clean, |b| b[last] = 0xFF));
        let at = rig.label("PW_FEND") + 2 * g as u16;
        spare_put(&mut rig, at, &end.to_le_bytes());
        assert_eq!(
            spare_get(&mut rig, at, 2),
            end.to_le_bytes(),
            "{what}: the end"
        );
        rig.poke(BLOCK, &[NOT_FOUND; 255]);
        let out = rig.call(GOAL, goal_regs(g as u8, 0));
        assert_eq!(out.status(), want, "{what}");
    }
}
