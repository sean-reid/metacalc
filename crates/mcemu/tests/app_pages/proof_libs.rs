//! Libraries the proof screen's refresh, ellipsis and tall-goal tests are built on, each built once.

use crate::built::{Built, staged};
use crate::proofs::{BASE, Token::*, number_of, packed, theorem};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// The library of `src` as one stage, and the assertion `label`.
pub fn one_stage(name: &str, src: &str, label: &str) -> (&'static Built, usize) {
    let bytes = packed(src);
    let n = usize::from(number_of(&bytes, label));
    let count = crate::table::header_of(&bytes).1 as usize;
    (staged(name, &bytes, &[count]), n)
}

/// `Q` with `wi` layers of implication and `wn` negations over `ph`, as a statement and as the steps that build it.
fn wff(wi: usize, wn: usize) -> (String, String) {
    let (mut text, mut steps) = ("ph".to_string(), "wph".to_string());
    for i in 0..wi {
        let (var, step) = if (i * 7 + i / 3) % 5 < 2 {
            ("ps", "wps")
        } else {
            ("ph", "wph")
        };
        text = format!("( {var} -> {text} )");
        steps = format!("{step} {steps} wi");
    }
    for _ in 0..wn {
        text = format!("-. {text}");
        steps = format!("{steps} wn");
    }
    (text, steps)
}

/// A theorem `big` of two hypotheses, `|- ph` and `|- Q`, whose root has two subgoals, `|- ph` and `|- ( ph -> Q )`,
/// the second four tokens longer than the root and proved from `|- Q`.
pub fn big_source(wi: usize, wn: usize) -> String {
    let (q, steps) = wff(wi, wn);
    format!(
        "$c ( ) -> -. wff |- $.\n$v ph ps $.\nwph $f wff ph $.\nwps $f wff ps $.\n\
         wi $a wff ( ph -> ps ) $.\nwn $a wff -. ph $.\n\
         ${{\n  min $e |- ph $.\n  maj $e |- ( ph -> ps ) $.\n  ax-mp $a |- ps $.\n$}}\n\
         ${{\n  bi.1 $e |- ps $.\n  ax-b $a |- ( ph -> ps ) $.\n$}}\n\
         ${{\n  big.1 $e |- ph $.\n  big.2 $e |- {q} $.\n  big $p |- {q} $= \
         wph {steps} big.1 wph {steps} big.2 ax-b ax-mp $.\n$}}\n"
    )
}

/// `big_source(wi, wn)` built, with the number of `big`.
pub fn big(wi: usize, wn: usize) -> (&'static Built, usize) {
    type Cache = Mutex<HashMap<(usize, usize), (&'static Built, usize)>>;
    static ALL: OnceLock<Cache> = OnceLock::new();
    let mut all = ALL.get_or_init(Default::default).lock().unwrap();
    *all.entry((wi, wn))
        .or_insert_with(|| one_stage(&format!("proof-big-{wi}-{wn}"), &big_source(wi, wn), "big"))
}

/// Theorems `k0` to `k{len - 1}`: `k0` is its hypothesis, and each later one applies the one before it to its hypothesis,
/// so a proof screen's by row names the theorem below it.
pub fn chain_source(len: usize) -> String {
    let mut src = String::from(BASE);
    src += &theorem("k0", &[("h", "|- p")], "|- p", &[], &[Num(1)]);
    for k in 1..len {
        let prev = format!("k{}", k - 1);
        src += &theorem(
            &format!("k{k}"),
            &[("h", "|- p")],
            "|- p",
            &[&prev],
            &[Num(0), Num(1), Num(2)],
        );
    }
    src
}

/// `chain_source(7)` built, with the number of its last theorem and of the one under each.
pub fn chain() -> (&'static Built, Vec<usize>) {
    static CHAIN: OnceLock<(&'static Built, Vec<usize>)> = OnceLock::new();
    CHAIN
        .get_or_init(|| {
            let src = chain_source(7);
            let (built, _) = one_stage("proof-chain", &src, "k6");
            let bytes = built.library.clone().unwrap();
            let numbers = (0..7)
                .map(|k| usize::from(number_of(&bytes, &format!("k{k}"))))
                .collect();
            (built, numbers)
        })
        .clone()
}

/// A statement `X` over `ph` of `d` layers of `wd` (eight `#` signs before a formula, one node) and `wn` more
/// negations: `2 + 8 d + wn` tokens with its typecode and `d + wn + 1` nodes.
fn dense(d: usize, wn: usize) -> (String, String) {
    let (mut text, mut steps) = ("ph".to_string(), "wph".to_string());
    for _ in 0..d {
        text = format!("{}{text}", "# ".repeat(8));
        steps = format!("{steps} wd");
    }
    for _ in 0..wn {
        text = format!("-. {text}");
        steps = format!("{steps} wn");
    }
    (text, steps)
}

/// A theorem `st` whose conclusion is `goal` and whose proof applies `axs` to one axiom per subgoal: the subgoals are
/// `subs`, each given as (layers of `wd`, negations), and appear in no statement of the theorem.
pub fn store_source(goal: (usize, usize), subs: &[(usize, usize)]) -> String {
    let k = subs.len();
    let vars: Vec<String> = (1..=k).map(|i| format!("x{i}")).collect();
    let mut src = String::from("$c ( ) -> -. # wff |- $.\n$v ph t ");
    src += &vars.join(" ");
    src += " $.\nwph $f wff ph $.\nwt $f wff t $.\n";
    for v in &vars {
        src += &format!("w{v} $f wff {v} $.\n");
    }
    src += "wn $a wff -. ph $.\n";
    src += "wd $a wff # # # # # # # # ph $.\n";
    for (i, &(d, n)) in subs.iter().enumerate() {
        src += &format!("ax{i} $a |- {} $.\n", dense(d, n).0);
    }
    src += "${\n";
    for (i, v) in vars.iter().enumerate() {
        src += &format!("  axs.{i} $e |- {v} $.\n");
    }
    src += "  axs $a |- t $.\n$}\n";
    let (gtext, gsteps) = dense(goal.0, goal.1);
    src += &format!("st $p |- {gtext} $= ");
    let mut proof = format!("{gsteps} ");
    for &(d, n) in subs {
        proof += &format!("{} ", dense(d, n).1);
    }
    for i in 0..k {
        proof += &format!("wph ax{i} ");
    }
    proof += "axs";
    src += &format!("{proof} $.\n");
    src
}

/// `store_source` built, with the number of `st`.
pub fn store(name: &str, goal: (usize, usize), subs: &[(usize, usize)]) -> (&'static Built, usize) {
    one_stage(name, &store_source(goal, subs), "st")
}

/// The bytes of `bytes` with the `which`th reference of theorem `label` set to `to`, the checksum written again.
pub fn patch_reference(bytes: &[u8], label: &str, which: usize, to: u16) -> Vec<u8> {
    let u16_at = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]) as usize;
    let u32_at = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let (count, directory) = (u16_at(14), u32_at(16));
    for i in 0..count {
        let mut at = u32_at(directory + 4 * i);
        let len = bytes[at + 1] as usize;
        if &bytes[at + 2..at + 2 + len] != label.as_bytes() {
            continue;
        }
        assert_eq!(bytes[at], 1, "{label} is a theorem");
        at += 2 + len;
        let hyps = bytes[at] as usize;
        at += 1;
        for _ in 0..hyps {
            at += if bytes[at] == 0 {
                2
            } else {
                2 + bytes[at + 1] as usize
            };
        }
        at += 2 + 2 * u16_at(at);
        at += 1 + bytes[at] as usize;
        at += 2 + 2 * u16_at(at);
        assert!(which < u16_at(at));
        return crate::proofs::edited(bytes, |b| {
            b[at + 2 + 2 * which..at + 4 + 2 * which].copy_from_slice(&to.to_le_bytes());
        });
    }
    panic!("no theorem {label}");
}

/// The chain's source with an axiom `axd` of one hypothesis that concludes another statement than the hypothesis.
pub fn chain_with_axd(len: usize) -> String {
    let mut src = chain_source(len);
    src += "${\n  dh $e |- p $.\n  axd $a |- ( p -> p ) $.\n$}\n";
    src += "$c , $.\nwk $a wff , p q $.\n";
    src += &theorem(
        "rj",
        &[],
        "|- ( ( p -> q ) -> ( r -> ( p -> q ) ) )",
        &["wi", "ax-1"],
        &[Num(0), Num(1), Num(3), Num(2), Num(4)],
    );
    src
}

/// `big_source` with an axiom of `k` hypotheses in place of `ax-mp`: the root's subgoals are `|- ph`, `|- ( ph -> Q )` and
/// `k - 2` more `|- ph`, so every subgoal after the second is left out when the second is past a cap.
pub fn fan_big_source(wi: usize, wn: usize, k: usize) -> String {
    let (q, steps) = wff(wi, wn);
    let mut src = String::from("$c ( ) -> -. wff |- $.\n$v ph ps t");
    for i in 1..=k {
        src += &format!(" x{i}");
    }
    src += " $.\nwph $f wff ph $.\nwps $f wff ps $.\nwt $f wff t $.\n";
    for i in 1..=k {
        src += &format!("wx{i} $f wff x{i} $.\n");
    }
    src += "wi $a wff ( ph -> ps ) $.\nwn $a wff -. ph $.\n";
    src += "${\n  bi.1 $e |- ps $.\n  ax-b $a |- ( ph -> ps ) $.\n$}\n${\n";
    for i in 1..=k {
        src += &format!("  axk.{i} $e |- x{i} $.\n");
    }
    src += "  axk $a |- t $.\n$}\n";
    src +=
        &format!("${{\n  big.1 $e |- ph $.\n  big.2 $e |- {q} $.\n  big $p |- {q} $= {steps} wph");
    src += &format!(" wph {steps} wi");
    for _ in 3..=k {
        src += " wph";
    }
    src += " big.1";
    src += &format!(" wph {steps} big.2 ax-b");
    for _ in 3..=k {
        src += " big.1";
    }
    src += " axk $.\n$}\n";
    src
}

/// `fan_big_source(wi, wn, k)` built, with the number of `big`.
pub fn fan_big(wi: usize, wn: usize, k: usize) -> (&'static Built, usize) {
    one_stage(
        &format!("proof-fanbig-{wi}-{wn}-{k}"),
        &fan_big_source(wi, wn, k),
        "big",
    )
}
