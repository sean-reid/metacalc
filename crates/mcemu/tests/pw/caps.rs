use crate::guard::prime;
use crate::host::*;
use crate::limits::chain;
use crate::proofs::*;
use crate::rig::*;
use crate::support::*;
use mcpack::library::decode;

/// The regions around the walk's bytes on the spare page, which no call may write.
pub fn neighbours(rig: &Rig) -> Vec<(&'static str, u16, u16)> {
    let l = |name: &str| rig.label(name);
    let low_end = l("FM_LOW") + 0x1100;
    vec![
        (
            "kernel's first page below the ready mark",
            l("KERNEL_RAM_LOW"),
            l("KV_READY") - l("KERNEL_RAM_LOW"),
        ),
        (
            "kernel's first page above the ready mark",
            l("KV_READY") + 2,
            l("KERNEL_RAM_LOW") + 0x100 - l("KV_READY") - 2,
        ),
        ("fm's headers", l("FM_LOW"), 0x100),
        (
            "links' room",
            l("PW_LINKS") + l("PW_MAX_LINKS"),
            l("PW_STACK_TOP") - l("PW_STACK_ROOM") - l("PW_LINKS") - l("PW_MAX_LINKS"),
        ),
        (
            "FM_LOW past the walk's",
            l("PW_STACK_TOP"),
            low_end - l("PW_STACK_TOP"),
        ),
        ("fm's variables", l("FM_RAM"), 0x100),
        ("fm's stack", l("FM_STACK"), 0x100),
        (
            "fm's glyphs",
            l("FM_GLYPHS"),
            l("FM_TOKENS") - l("FM_GLYPHS"),
        ),
        (
            "past the tokens",
            l("FM_TOKENS") + l("FM_TOKENS_SIZE"),
            l("LIB_BOUNCE") - l("FM_TOKENS") - l("FM_TOKENS_SIZE"),
        ),
    ]
}

pub fn snapshot(rig: &mut Rig, regions: &[(&'static str, u16, u16)]) -> Vec<Vec<u8>> {
    let s = Spare::of(rig);
    regions
        .iter()
        .map(|&(_, at, len)| s.0[s.at(at)..s.at(at) + usize::from(len)].to_vec())
        .collect()
}

pub struct Case {
    pub bytes: Vec<u8>,
    pub n: u16,
}

/// Walks the case on a primed machine: the status, the table or nothing, the block seeded, the
/// neighbours the same before and after.
pub fn at_the_boundary(case: &Case, status: u8) -> Option<Table> {
    let mut rig = Rig::with_image(PW);
    prime(&mut rig);
    rig.load(&case.bytes);
    rig.open_ok();
    let regions = neighbours(&rig);
    let before = snapshot(&mut rig, &regions);
    rig.seed_result();
    let out = rig.shape(case.n, provable(&case.bytes).unwrap());
    assert_eq!(out.status(), status);
    let after = snapshot(&mut rig, &regions);
    for ((name, _, _), (b, a)) in regions.iter().zip(before.iter().zip(&after)) {
        assert_eq!(b, a, "{name}");
    }
    assert!(!after.iter().all(|r| r.iter().all(|&b| b == 0)), "primed");
    if status == ST_OK {
        let z = read_table(&mut rig);
        let library = decode(&case.bytes).unwrap();
        assert_eq!(
            Some(z.clone()),
            mirror(&library, &case.bytes, usize::from(case.n))
        );
        Some(z)
    } else {
        assert_eq!(rig.result_bytes(), [MARK; 8], "the block");
        None
    }
}

fn source_with(arities: &[usize]) -> String {
    let mut src = String::from(BASE);
    for &k in arities {
        src += "${\n";
        for i in 0..k {
            src += &format!("  e{k}x{i} $e |- p $.\n");
        }
        src += &format!("  ax{k} $a |- p $.\n$}}\n");
    }
    src
}

/// A theorem whose goals have `arities` subgoals each, a chain over one saved goal: each level
/// takes the level before it, the first the hypothesis, and the saved goal for the rest.
pub fn fanout(arities: &[usize]) -> Case {
    let mut kinds: Vec<usize> = arities.to_vec();
    kinds.sort();
    kinds.dedup();
    let mut proof = vec![Num(0); arities.len()];
    proof.extend([Num(1), Save]);
    let saved = 1 + 1 + kinds.len();
    for &k in arities {
        let reuses = k - 1;
        proof.extend(vec![Num(saved); reuses]);
        let at = kinds.iter().position(|&x| x == k).unwrap();
        proof.push(Num(2 + at));
    }
    let names: Vec<String> = kinds.iter().map(|k| format!("ax{k}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut src = source_with(&kinds);
    src += &theorem("tgt", &[("h", "|- p")], "|- p", &names, &proof);
    let bytes = packed(&src);
    let n = number_of(&bytes, "tgt");
    Case { bytes, n }
}

fn links_of(case: &Case) -> usize {
    let library = decode(&case.bytes).unwrap();
    mirror(&library, &case.bytes, usize::from(case.n))
        .unwrap()
        .links as usize
}

#[test]
fn a_goal_with_31_subgoals_is_read_and_one_with_32_is_refused() {
    let case = fanout(&[31]);
    assert_eq!(links_of(&case), 31, "the precondition");
    let z = at_the_boundary(&case, ST_OK).unwrap();
    assert_eq!(z.rows.last().unwrap().subgoals.len(), 31);
    let case = fanout(&[32]);
    let library = decode(&case.bytes).unwrap();
    let a = &library.assertions[usize::from(number_of(&case.bytes, "ax32"))];
    assert_eq!(
        a.hypotheses.len(),
        33,
        "the precondition: 32 essentials and a float"
    );
    at_the_boundary(&case, SUBGOALS);
}

#[test]
fn the_links_table_holds_its_cap_and_refuses_one_more() {
    let rig = Rig::with_image(PW);
    let cap = usize::from(rig.label("PW_MAX_LINKS"));
    assert!(cap >= 765, "{cap}");
    let full = cap / 31;
    let rest = cap - 31 * full;
    let mut arities = vec![31; full];
    arities.insert(0, rest);
    let case = fanout(&arities);
    assert_eq!(links_of(&case), cap, "the precondition: the cap itself");
    let z = at_the_boundary(&case, ST_OK).unwrap();
    assert_eq!(usize::from(z.links), cap);
    let mut arities = vec![31; full];
    arities.insert(0, rest + 1);
    let case = fanout(&arities);
    assert_eq!(links_of(&case), cap + 1, "the precondition: one more");
    at_the_boundary(&case, LINKS);
}

/// A theorem whose goals each take the one below twice: 2^24 - 1 nodes, and with `extra` one more
/// goal on the root, 2^24.
pub fn doubling(extra: bool) -> Case {
    let levels = 23;
    let mut proof = vec![Num(0); levels + usize::from(extra)];
    proof.extend([Num(1)]);
    for i in 0..levels {
        proof.extend([Save, Num(3 + usize::from(extra) + i), Num(2)]);
    }
    let mut src = String::from(BASE);
    src += "${\n  u1 $e |- p $.\n  ax-u $a |- p $.\n$}\n";
    let names: &[&str] = if extra { &["ax-c", "ax-u"] } else { &["ax-c"] };
    if extra {
        proof.push(Num(3));
    }
    src += &theorem("tgt", &[("h", "|- p")], "|- p", names, &proof);
    let bytes = packed(&src);
    let n = number_of(&bytes, "tgt");
    Case { bytes, n }
}

#[test]
fn a_total_of_16777215_is_read_and_one_of_16777216_is_refused() {
    let case = doubling(false);
    let library = decode(&case.bytes).unwrap();
    let want = mirror(&library, &case.bytes, usize::from(case.n)).unwrap();
    assert_eq!(want.total, (1 << 24) - 1, "the precondition");
    let z = at_the_boundary(&case, ST_OK).unwrap();
    assert_eq!(z.total, 16_777_215);
    let case = doubling(true);
    let library = decode(&case.bytes).unwrap();
    let a = &library.assertions[usize::from(case.n)];
    assert!(matches!(
        a.proof.last(),
        Some(mcpack::library::Step::Number(_))
    ));
    at_the_boundary(&case, TOTAL);
}

#[test]
fn the_255th_goal_is_read_and_the_256th_refused_with_the_neighbours_untouched() {
    let (bytes, n) = chain(127, false);
    at_the_boundary(&Case { bytes, n }, ST_OK);
    let (bytes, n) = chain(128, true);
    at_the_boundary(&Case { bytes, n }, GOALS);
}

/// Appends to `out` the steps that leave one entry of size `size` on the stack, counting the goals
/// they make and the saved steps they use: a hypothesis is 1, an odd size is a goal over two uses
/// of the entry for half of it less one, an even size a goal over the entry for one less.
fn grow(size: u64, saved: &mut usize, goals: &mut usize, out: &mut Vec<Token>) {
    *goals += 1;
    if size == 1 {
        out.push(Num(0));
    } else if size % 2 == 1 {
        grow((size - 1) / 2, saved, goals, out);
        out.extend([Save, Num(4 + *saved), Num(2)]);
        *saved += 1;
    } else {
        grow(size - 1, saved, goals, out);
        out.push(Num(1));
    }
}

/// A theorem of no variables whose root takes three subgoals, a tree of `x` nodes, a chain of
/// `chain + 1` and one hypothesis, so that their sizes add up to 2^24 - 1 - the root's own is the
/// 2^24th node. Returns the case and the number of goals the walk makes, the root the last.
fn crowded(chain: usize) -> (Case, usize) {
    let x = (1u64 << 24) - 3 - chain as u64;
    let (mut saved, mut goals, mut proof) = (0, 0, Vec::new());
    grow(x, &mut saved, &mut goals, &mut proof);
    proof.push(Num(0));
    proof.extend(vec![Num(1); chain]);
    proof.push(Num(0));
    proof.push(Num(3));
    goals += chain + 1 + 1 + 1;
    let mut src = String::from(BASE);
    src += "${ a1 $e |- ( ) $. ax1 $a |- ( ) $. $}\n";
    src += "${ d1 $e |- ( ) $. d2 $e |- ( ) $. axD $a |- ( ) $. $}\n";
    src += "${ s1 $e |- ( ) $. s2 $e |- ( ) $. s3 $e |- ( ) $. axT $a |- ( ) $. $}\n";
    src += &theorem(
        "tgt",
        &[("h", "|- ( )")],
        "|- ( )",
        &["ax1", "axD", "axT"],
        &proof,
    );
    let bytes = packed(&src);
    let n = number_of(&bytes, "tgt");
    (Case { bytes, n }, goals)
}

#[test]
fn a_goal_that_is_the_256th_is_refused_as_that_when_its_subgoals_add_up_to_16777215() {
    for chain in [211, 212] {
        let (case, goals) = crowded(chain);
        assert_eq!(goals, 256, "the precondition");
        let library = decode(&case.bytes).unwrap();
        let table = mirror(&library, &case.bytes, usize::from(case.n)).unwrap();
        assert_eq!(table.rows.len(), 256, "the precondition: the host's count");
        let root = table.rows.last().unwrap();
        let sum: u32 = root
            .subgoals
            .iter()
            .map(|&g| table.rows[usize::from(g)].size)
            .sum();
        assert_eq!(sum, 16_777_215, "the precondition: the subgoals' sizes");
        assert_eq!(root.subgoals.len(), 3);
        at_the_boundary(&case, GOALS);
    }
}
