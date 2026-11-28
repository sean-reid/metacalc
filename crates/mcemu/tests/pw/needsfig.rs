//! The figures needs.rs measures, exactly, so that a change that moves one fails.

use crate::libs::{LIBRARIES, shipped};
use crate::needs::measure;
use crate::proofs::{fixture, packed};
use crate::sources::{equality_source, syntax_source};

pub fn expected(name: &str) -> &'static str {
    match name {
        "equality" => "\
proofs: 4
save markers a proof: 1 / 2 / 2 (eqm)
save markers a proof, a syntax step: 1 / 2 / 2 (eqm)
syntax steps a goal's floats name, a proof: 0 / 2 / 2 (eqm)
syntax steps some goal reaches, a proof: 0 / 2 / 2 (eqm)
syntax steps one goal names: 2 / 2 / 2 (eqm 1)
syntax steps one goal reaches: 2 / 2 / 2 (eqm 1)
goals built from steps: 1
of them with no float: 0
of them with floats and no essential: 1
of them needing a float end: 0
a float after an essential: 0
goals needing a float end, a proof: 0 / 0 / 0 ()
referenced syntax steps, all proofs: 2
bytes of a referenced saved entry: 3 / 3 / 3 (eqm)
of them over 255: 0
save markers inside a referenced entry: 0 / 0 / 0 ()
entries a first-marker stop ends early: 0
bytes from first step to float end: none
of them over 255: 0
float end not the first subgoal's begin: 0
the skim ends at the float end, goals: 0
the skim cannot tell, goals: 0
skim steps where it stops: none
skim steps, the table's begin first: none
skim steps, goals the table misses: none
hybrid answered by the table: 0
steps from first step to own, the full skim: none
steps built with begins known, a goal: 8 / 8 / 8 (eqm 1)
goals a skim reading 0 ahead gets wrong: 0
smallest of them, 0 ahead: 
goals a skim reading 1 ahead gets wrong: 0
smallest of them, 1 ahead: 
views: 6
statements most in a view: 3
tokens loaded for a view: 16 / 30 / 30 (eqm 2)
syntax steps one view reaches: 0 / 2 / 2 (eqm 1)
view: skim of the floats: 0 / 2 / 2 (eqm 1)
view: arity passes: 0 / 6 / 6 (eqm 1)
view: skims of saved entries: 0 / 6 / 6 (eqm 1)
view: builds: 0 / 8 / 8 (eqm 1)
view: passes over the proof: 0 / 1 / 1 (eqm 1)
view: total steps: 0 / 22 / 22 (eqm 1)
view: passes at the worst total: 1
views over 256 tokens: 0
views over 384 tokens: 0
views over 448 tokens: 0
views over 512 tokens: 0
views over 640 tokens: 0
views over 768 tokens: 0
cap goals: 1 / 3 / 3 (eqm)
proofs over 2 goals: 1
proofs over 255 goals: 0
cap links: 0 / 2 / 2 (eqm)
proofs over 1 links: 1
proofs over 360 links: 0
cap subgoals: 0 / 2 / 2 (eqm)
proofs over 1 subgoals: 1
proofs over 31 subgoals: 0
cap references: 3 / 4 / 4 (eqm)
proofs over 3 references: 1
proofs over 192 references: 0
cap stack: 3 / 5 / 5 (eqm)
proofs over 4 stack: 1
proofs over 256 stack: 0
cap saves: 1 / 2 / 2 (eqm)
proofs over 1 saves: 1
proofs over 256 saves: 0
cap hypotheses: 2 / 3 / 3 (eqm)
proofs over 2 hypotheses: 1
proofs over 112 hypotheses: 0",
        "fixture" => "\
proofs: 8
save markers a proof: 1 / 1 / 1 (use2)
save markers a proof, a syntax step: 0 / 1 / 1 (syn1)
syntax steps a goal's floats name, a proof: 0 / 1 / 1 (mp2s)
syntax steps some goal reaches, a proof: 0 / 1 / 1 (mp2s)
syntax steps one goal names: 0 / 1 / 1 (mp2s 2)
syntax steps one goal reaches: 0 / 1 / 1 (mp2s 2)
goals built from steps: 3
of them with no float: 0
of them with floats and no essential: 0
of them needing a float end: 3
a float after an essential: 0
goals needing a float end, a proof: 0 / 1 / 1 (mp2)
referenced syntax steps, all proofs: 1
bytes of a referenced saved entry: 1 / 1 / 1 (mp2s)
of them over 255: 0
save markers inside a referenced entry: 0 / 0 / 0 ()
entries a first-marker stop ends early: 0
bytes from first step to float end: 2 / 2 / 2 (mp2 2)
of them over 255: 0
float end not the first subgoal's begin: 0
the skim ends at the float end, goals: 3
the skim cannot tell, goals: 0
skim steps where it stops: 3 / 3 / 3 (mp2 2)
skim steps, the table's begin first: 0 / 0 / 0 ()
skim steps, goals the table misses: none
hybrid answered by the table: 3
steps from first step to own, the full skim: 4 / 4 / 4 (mp2 2)
steps built with begins known, a goal: 2 / 3 / 3 (mp2s 2)
goals a skim reading 0 ahead gets wrong: 0
smallest of them, 0 ahead: 
goals a skim reading 1 ahead gets wrong: 0
smallest of them, 1 ahead: 
views: 22
statements most in a view: 4
tokens loaded for a view: 6 / 12 / 12 (use3 1)
syntax steps one view reaches: 0 / 1 / 1 (mp2s 2)
view: skim of the floats: 0 / 2 / 2 (mp2 2)
view: arity passes: 0 / 1 / 1 (mp2s 2)
view: skims of saved entries: 0 / 1 / 1 (mp2s 2)
view: builds: 0 / 3 / 3 (mp2s 2)
view: passes over the proof: 0 / 1 / 1 (mp2s 2)
view: total steps: 0 / 7 / 7 (mp2s 2)
view: passes at the worst total: 1
views over 256 tokens: 0
views over 384 tokens: 0
views over 448 tokens: 0
views over 512 tokens: 0
views over 640 tokens: 0
views over 768 tokens: 0
cap goals: 2 / 5 / 5 (mp2)
proofs over 4 goals: 2
proofs over 255 goals: 0
cap links: 3 / 4 / 4 (mp2)
proofs over 3 links: 3
proofs over 360 links: 0
cap subgoals: 2 / 3 / 3 (use3)
proofs over 2 subgoals: 1
proofs over 31 subgoals: 0
cap references: 1 / 2 / 2 (sv2)
proofs over 1 references: 1
proofs over 192 references: 0
cap stack: 4 / 6 / 6 (mp2)
proofs over 5 stack: 2
proofs over 256 stack: 0
cap saves: 1 / 1 / 1 (use2)
proofs over 0 saves: 5
proofs over 256 saves: 0
cap hypotheses: 2 / 6 / 6 (mp2)
proofs over 5 hypotheses: 2
proofs over 112 hypotheses: 0",
        "pred" => "\
proofs: 1125
save markers a proof: 0 / 9 / 22 (mo4)
save markers a proof, a syntax step: 0 / 9 / 19 (mo4)
syntax steps a goal's floats name, a proof: 0 / 9 / 19 (mo4)
syntax steps some goal reaches, a proof: 0 / 9 / 19 (mo4)
syntax steps one goal names: 0 / 4 / 6 (pm5.32 4)
syntax steps one goal reaches: 0 / 5 / 8 (sbbi 4)
goals built from steps: 2186
of them with no float: 7
of them with floats and no essential: 1067
of them needing a float end: 1112
a float after an essential: 0
goals needing a float end, a proof: 1 / 6 / 30 (mo4)
referenced syntax steps, all proofs: 908
bytes of a referenced saved entry: 3 / 15 / 21 (sbal)
of them over 255: 0
save markers inside a referenced entry: 0 / 4 / 6 (pm5.32)
entries a first-marker stop ends early: 174
bytes from first step to float end: 4 / 17 / 31 (sbequ2 8)
of them over 255: 0
float end not the first subgoal's begin: 6
the skim ends at the float end, goals: 630
the skim cannot tell, goals: 482
skim steps where it stops: 5 / 8 / 15 (sbt 4)
skim steps, the table's begin first: 0 / 0 / 15 (sbt 4)
skim steps, goals the table misses: 5 / 15 / 15 (sbt 4)
hybrid answered by the table: 1106
steps from first step to own, the full skim: 6 / 69 / 129 (mo4 42)
steps built with begins known, a goal: 4 / 34 / 65 (eu6 13)
goals a skim reading 0 ahead gets wrong: 158
smallest of them, 0 ahead: mpi 1 stops where notnotri 2 goes on: 2 floats, 1 essentials, steps [0, 0] then [], the first 2 of 3
goals a skim reading 1 ahead gets wrong: 54
smallest of them, 1 ahead: exexw 5 stops where mp2 3 goes on: 2 floats, 2 essentials, steps [0, 0] then [0], the first 2 of 4
views: 4558
statements most in a view: 7
tokens loaded for a view: 18 / 96 / 194 (sbbi 7)
syntax steps one view reaches: 0 / 6 / 10 (pm5.32 8)
view: skim of the floats: 2 / 17 / 33 (sbi1 7)
view: arity passes: 0 / 45 / 186 (mo4 41)
view: skims of saved entries: 0 / 30 / 62 (sbal 10)
view: builds: 3 / 57 / 130 (sbal 10)
view: passes over the proof: 0 / 2 / 3 (2sb5 5)
view: total steps: 6 / 146 / 274 (mo4 41)
view: passes at the worst total: 2
views over 256 tokens: 0
views over 384 tokens: 0
views over 448 tokens: 0
views over 512 tokens: 0
views over 640 tokens: 0
views over 768 tokens: 0
cap goals: 4 / 13 / 44 (mo4)
proofs over 43 goals: 1
proofs over 255 goals: 0
cap links: 3 / 12 / 46 (mo4)
proofs over 45 links: 1
proofs over 360 links: 0
cap subgoals: 2 / 3 / 6 (hbn1w)
proofs over 5 subgoals: 1
proofs over 31 subgoals: 0
cap references: 3 / 14 / 44 (mo4)
proofs over 43 references: 1
proofs over 192 references: 0
cap stack: 8 / 23 / 57 (mo4)
proofs over 56 stack: 1
proofs over 256 stack: 0
cap saves: 0 / 9 / 22 (mo4)
proofs over 21 saves: 1
proofs over 256 saves: 0
cap hypotheses: 4 / 9 / 13 (syl221anc)
proofs over 12 hypotheses: 1
proofs over 112 hypotheses: 0",
        "prop" => "\
proofs: 756
save markers a proof: 0 / 6 / 12 (pm5.32)
save markers a proof, a syntax step: 0 / 6 / 12 (pm5.32)
syntax steps a goal's floats name, a proof: 0 / 6 / 12 (pm5.32)
syntax steps some goal reaches, a proof: 0 / 6 / 12 (pm5.32)
syntax steps one goal names: 0 / 3 / 6 (pm5.32 4)
syntax steps one goal reaches: 0 / 4 / 6 (impbi 1)
goals built from steps: 1074
of them with no float: 6
of them with floats and no essential: 498
of them needing a float end: 570
a float after an essential: 0
goals needing a float end, a proof: 1 / 4 / 8 (oplem1)
referenced syntax steps, all proofs: 256
bytes of a referenced saved entry: 3 / 14 / 17 (pm5.32)
of them over 255: 0
save markers inside a referenced entry: 0 / 3 / 6 (pm5.32)
entries a first-marker stop ends early: 20
bytes from first step to float end: 4 / 10 / 21 (bibi2d 5)
of them over 255: 0
float end not the first subgoal's begin: 0
the skim ends at the float end, goals: 452
the skim cannot tell, goals: 118
skim steps where it stops: 5 / 8 / 10 (exp53 1)
skim steps, the table's begin first: 0 / 0 / 0 ()
skim steps, goals the table misses: none
hybrid answered by the table: 570
steps from first step to own, the full skim: 5 / 28 / 40 (oplem1 11)
steps built with begins known, a goal: 3 / 27 / 54 (impbi 2)
goals a skim reading 0 ahead gets wrong: 89
smallest of them, 0 ahead: mpi 1 stops where notnotri 2 goes on: 2 floats, 1 essentials, steps [0, 0] then [], the first 2 of 3
goals a skim reading 1 ahead gets wrong: 29
smallest of them, 1 ahead: pm4.71 1 stops where simplbi 1 goes on: 2 floats, 1 essentials, steps [0, 0] then [0], the first 2 of 4
views: 2782
statements most in a view: 6
tokens loaded for a view: 16 / 82 / 180 (cases2 9)
syntax steps one view reaches: 0 / 4 / 10 (pm5.32 8)
view: skim of the floats: 2 / 11 / 27 (bibi2d 5)
view: arity passes: 0 / 21 / 47 (biass 7)
view: skims of saved entries: 0 / 16 / 44 (pm5.32 8)
view: builds: 2 / 30 / 98 (biadan 7)
view: passes over the proof: 0 / 1 / 2 (impbi 1)
view: total steps: 4 / 71 / 192 (biadan 7)
view: passes at the worst total: 1
views over 256 tokens: 0
views over 384 tokens: 0
views over 448 tokens: 0
views over 512 tokens: 0
views over 640 tokens: 0
views over 768 tokens: 0
cap goals: 3 / 9 / 14 (oplem1)
proofs over 13 goals: 1
proofs over 255 goals: 0
cap links: 2 / 8 / 13 (oplem1)
proofs over 12 links: 1
proofs over 360 links: 0
cap subgoals: 2 / 3 / 5 (syl221anc)
proofs over 4 subgoals: 1
proofs over 31 subgoals: 0
cap references: 3 / 10 / 12 (dedlema)
proofs over 11 references: 3
proofs over 192 references: 0
cap stack: 8 / 15 / 22 (oplem1)
proofs over 21 stack: 1
proofs over 256 stack: 0
cap saves: 0 / 6 / 12 (pm5.32)
proofs over 11 saves: 1
proofs over 256 saves: 0
cap hypotheses: 5 / 9 / 13 (syl221anc)
proofs over 12 hypotheses: 1
proofs over 112 hypotheses: 0",
        "ring" => "\
proofs: 3049
save markers a proof: 0 / 33 / 74 (oprabidw)
save markers a proof, a syntax step: 0 / 31 / 69 (oprabidw)
syntax steps a goal's floats name, a proof: 0 / 31 / 69 (oprabidw)
syntax steps some goal reaches, a proof: 0 / 31 / 69 (oprabidw)
syntax steps one goal names: 1 / 6 / 10 (tfrlem7 19)
syntax steps one goal reaches: 1 / 12 / 17 (tfrlem1 47)
goals built from steps: 13871
of them with no float: 263
of them with floats and no essential: 6290
of them needing a float end: 7318
a float after an essential: 0
goals needing a float end, a proof: 1 / 26 / 70 (oprabidw)
referenced syntax steps, all proofs: 10564
bytes of a referenced saved entry: 3 / 29 / 84 (isrng)
of them over 255: 0
save markers inside a referenced entry: 0 / 8 / 23 (isrng)
entries a first-marker stop ends early: 3070
bytes from first step to float end: 4 / 30 / 100 (isrng 50)
of them over 255: 0
float end not the first subgoal's begin: 292
the skim ends at the float end, goals: 1945
the skim cannot tell, goals: 5373
skim steps where it stops: 5 / 14 / 38 (iserd 11)
skim steps, the table's begin first: 0 / 6 / 15 (sbt 4)
skim steps, goals the table misses: 5 / 13 / 15 (sbt 4)
hybrid answered by the table: 7026
steps from first step to own, the full skim: 13 / 268 / 638 (oprabidw 112)
steps built with begins known, a goal: 8 / 94 / 246 (ringrng 12)
goals a skim reading 0 ahead gets wrong: 1942
smallest of them, 0 ahead: mpi 1 stops where notnotri 2 goes on: 2 floats, 1 essentials, steps [0, 0] then [], the first 2 of 3
goals a skim reading 1 ahead gets wrong: 968
smallest of them, 1 ahead: exexw 5 stops where mp2 3 goes on: 2 floats, 2 essentials, steps [0, 0] then [0], the first 2 of 4
views: 20000
statements most in a view: 13
tokens loaded for a view: 26 / 194 / 808 (ringrng 12)
syntax steps one view reaches: 1 / 13 / 25 (isrng 41)
view: skim of the floats: 3 / 33 / 96 (ringcomlem 27)
view: arity passes: 3 / 442 / 1414 (oprabidw 65)
view: skims of saved entries: 2 / 75 / 216 (isrng 45)
view: builds: 5 / 200 / 740 (tfrlem5 32)
view: passes over the proof: 1 / 3 / 6 (tfrlem1 14)
view: total steps: 16 / 667 / 1501 (oprabidw 65)
view: passes at the worst total: 4
views over 256 tokens: 79
views over 384 tokens: 4
views over 448 tokens: 4
views over 512 tokens: 3
views over 640 tokens: 2
views over 768 tokens: 1
cap goals: 4 / 45 / 115 (oprabidw)
proofs over 114 goals: 1
proofs over 255 goals: 0
cap links: 3 / 47 / 119 (oprabidw)
proofs over 118 links: 1
proofs over 360 links: 0
cap subgoals: 2 / 4 / 12 (ovmpodx)
proofs over 11 subgoals: 1
proofs over 31 subgoals: 0
cap references: 6 / 47 / 81 (addrid)
proofs over 80 references: 1
proofs over 192 references: 0
cap stack: 9 / 54 / 124 (tfrlem9)
proofs over 123 stack: 1
proofs over 256 stack: 0
cap saves: 0 / 33 / 74 (oprabidw)
proofs over 73 saves: 1
proofs over 256 saves: 0
cap hypotheses: 4 / 12 / 24 (ovmpodxf)
proofs over 23 hypotheses: 1
proofs over 112 hypotheses: 0",
        "syntax" => "\
proofs: 5
save markers a proof: 1 / 2 / 2 (deep)
save markers a proof, a syntax step: 1 / 1 / 1 (twice)
syntax steps a goal's floats name, a proof: 0 / 1 / 1 (chain)
syntax steps some goal reaches, a proof: 0 / 1 / 1 (chain)
syntax steps one goal names: 0 / 1 / 1 (chain 1)
syntax steps one goal reaches: 0 / 1 / 1 (chain 1)
goals built from steps: 4
of them with no float: 0
of them with floats and no essential: 1
of them needing a float end: 3
a float after an essential: 0
goals needing a float end, a proof: 0 / 2 / 2 (late)
referenced syntax steps, all proofs: 1
bytes of a referenced saved entry: 3 / 3 / 3 (chain)
of them over 255: 0
save markers inside a referenced entry: 0 / 0 / 0 ()
entries a first-marker stop ends early: 0
bytes from first step to float end: 1 / 3 / 3 (deep 2)
of them over 255: 0
float end not the first subgoal's begin: 1
the skim ends at the float end, goals: 3
the skim cannot tell, goals: 0
skim steps where it stops: 2 / 4 / 4 (deep 2)
skim steps, the table's begin first: 0 / 2 / 2 (late 4)
skim steps, goals the table misses: 2 / 2 / 2 (late 4)
hybrid answered by the table: 2
steps from first step to own, the full skim: 3 / 5 / 5 (deep 2)
steps built with begins known, a goal: 3 / 8 / 8 (chain 1)
goals a skim reading 0 ahead gets wrong: 1
smallest of them, 0 ahead: late 2 stops where deep 2 goes on: 1 floats, 2 essentials, steps [0] then [], the first 1 of 3
goals a skim reading 1 ahead gets wrong: 0
smallest of them, 1 ahead: 
views: 15
statements most in a view: 3
tokens loaded for a view: 6 / 42 / 42 (chain 2)
syntax steps one view reaches: 0 / 1 / 1 (chain 1)
view: skim of the floats: 0 / 6 / 6 (deep 3)
view: arity passes: 0 / 3 / 3 (chain 1)
view: skims of saved entries: 0 / 3 / 3 (chain 1)
view: builds: 0 / 8 / 8 (chain 1)
view: passes over the proof: 0 / 1 / 1 (chain 1)
view: total steps: 0 / 16 / 16 (chain 1)
view: passes at the worst total: 1
views over 256 tokens: 0
views over 384 tokens: 0
views over 448 tokens: 0
views over 512 tokens: 0
views over 640 tokens: 0
views over 768 tokens: 0
cap goals: 3 / 6 / 6 (late)
proofs over 5 goals: 1
proofs over 255 goals: 0
cap links: 2 / 6 / 6 (late)
proofs over 5 links: 1
proofs over 360 links: 0
cap subgoals: 2 / 2 / 2 (chain)
proofs over 1 subgoals: 3
proofs over 31 subgoals: 0
cap references: 2 / 3 / 3 (chain)
proofs over 2 references: 2
proofs over 192 references: 0
cap stack: 4 / 5 / 5 (chain)
proofs over 4 stack: 2
proofs over 256 stack: 0
cap saves: 1 / 2 / 2 (deep)
proofs over 1 saves: 1
proofs over 256 saves: 0
cap hypotheses: 2 / 3 / 3 (chain)
proofs over 2 hypotheses: 2
proofs over 112 hypotheses: 0",
        _ => panic!("no figures for {name}"),
    }
}

fn measured(name: &str, bytes: &[u8]) -> (String, String) {
    let got = measure(bytes).join("\n");
    println!("--- {name}\n{got}\n---");
    (name.to_string(), got)
}

fn agree(got: Vec<(String, String)>) {
    for (name, lines) in got {
        assert_eq!(lines, expected(&name), "{name}");
    }
}

#[test]
fn the_fixtures_need_what_the_host_measures() {
    agree(vec![
        measured("fixture", &fixture()),
        measured("syntax", &packed(&syntax_source())),
        measured("equality", &packed(&equality_source())),
    ]);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding the .mclib of prop, pred, ring>"]
fn the_shipped_libraries_need_what_the_host_measures() {
    agree(LIBRARIES.iter().map(|n| measured(n, &shipped(n))).collect());
}
