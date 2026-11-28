//! The walk's caps against the shipped libraries: the worst of each cap, with its theorem, taken
//! from the figures needsfig.rs holds, under the cap of the Z80 and of the model, no theorem
//! refused by either, and each cap's margin printed.

use crate::libs::{LIBRARIES, shipped};
use crate::needsfig::expected;
use crate::rig::*;
use crate::shape::model_of;
use crate::support::*;
use mcpack::library::decode;
use mcui::caps;

/// The measure's name in needsfig, the Z80's label for its cap, and the model's.
const CAPS: [(&str, &str, usize); 7] = [
    ("goals", "PW_MAX_GOALS", caps::MAX_GOALS),
    ("links", "PW_MAX_LINKS", caps::MAX_LINKS),
    ("subgoals", "PW_MAX_SUBGOALS", caps::MAX_SUBGOALS),
    ("references", "PW_MAX_REFS", caps::MAX_REFS),
    ("stack", "PW_MAX_ENTRIES", caps::MAX_STACK_ENTRIES),
    ("saves", "PW_MAX_SAVED", caps::MAX_SAVED_STEPS),
    ("hypotheses", "PW_MAX_HYPS", caps::MAX_THEOREM_HYPOTHESES),
];

/// The worst of each cap in each shipped library and the theorem that has it.
const WORST: [(&str, [(usize, &str); 7]); 3] = [
    (
        "prop",
        [
            (14, "oplem1"),
            (13, "oplem1"),
            (5, "syl221anc"),
            (12, "dedlema"),
            (22, "oplem1"),
            (12, "pm5.32"),
            (13, "syl221anc"),
        ],
    ),
    (
        "pred",
        [
            (44, "mo4"),
            (46, "mo4"),
            (6, "hbn1w"),
            (44, "mo4"),
            (57, "mo4"),
            (22, "mo4"),
            (13, "syl221anc"),
        ],
    ),
    (
        "ring",
        [
            (115, "oprabidw"),
            (119, "oprabidw"),
            (12, "ovmpodx"),
            (81, "addrid"),
            (124, "tfrlem9"),
            (74, "oprabidw"),
            (24, "ovmpodxf"),
        ],
    ),
];

/// The worst value and its theorem on the line "cap <measure>: median / p99 / worst (theorem)".
fn figure(library: &str, measure: &str) -> (usize, String) {
    let text = expected(library);
    let line = text
        .lines()
        .find_map(|l| l.strip_prefix(&format!("cap {measure}: ")))
        .unwrap_or_else(|| panic!("{library} has no line for {measure}"));
    let worst = line.split(" / ").nth(2).expect("a worst");
    let (value, rest) = worst.split_once(" (").expect("a theorem");
    (
        value.parse().unwrap(),
        rest.trim_end_matches(')').to_string(),
    )
}

#[test]
fn the_caps_of_the_walk_are_the_models_and_each_is_over_the_worst_of_every_shipped_library() {
    let rig = Rig::with_image(PW);
    for (measure, label, model) in CAPS {
        assert_eq!(usize::from(rig.label(label)), model, "{measure}: the Z80's");
    }
    assert_eq!(caps::MAX_SAVED_STEPS, 256);
    assert!(
        usize::from(rig.label("CAP_SAVED_ENTRIES")) > caps::MAX_SAVED_STEPS,
        "the kernel's cap on save markers is above the walk's"
    );
    for (library, worst) in WORST {
        for ((measure, _, cap), (value, theorem)) in CAPS.iter().zip(worst) {
            let (got, at) = figure(library, measure);
            assert_eq!((got, at.as_str()), (value, theorem), "{library}: {measure}");
            assert!(value < *cap, "{library}: {measure}: {value} of {cap}");
            println!(
                "{library}: {measure}: cap {cap} over worst {value} ({theorem}) = {:.2}",
                *cap as f64 / value as f64
            );
        }
    }
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn no_theorem_of_the_shipped_libraries_is_refused_by_the_model_or_by_the_walk() {
    let mut got = Vec::new();
    for name in LIBRARIES {
        let bytes = shipped(name);
        let library = decode(&bytes).unwrap();
        let lib = model_of(name, &bytes);
        let tc = provable(&bytes).unwrap();
        let mut rig = opened(&bytes);
        let (mut walked, mut syntax) = (0, 0);
        for (n, a) in library
            .assertions
            .iter()
            .enumerate()
            .filter(|(_, a)| a.theorem)
        {
            rig.seed_result();
            match rig.shape(n as u16, tc).status() {
                SYNTAX => syntax += 1,
                ST_OK => {
                    lib.goals(n)
                        .unwrap_or_else(|e| panic!("{name}: {}: the model: {e}", a.label));
                    walked += 1;
                }
                status => panic!("{name}: {}: the walk refuses with {status}", a.label),
            }
        }
        got.push((name, walked, syntax));
    }
    assert_eq!(
        got,
        [("prop", 756, 0), ("pred", 1125, 2), ("ring", 3049, 2)]
    );
}
