//! fm_drop and the width cache through the app's far entries on the stub OS, the library of real
//! proofs: a walk overwrites cached widths, and after fm_drop a load measures them again, so fm lays
//! the statement out as a fresh fm_open on a fresh machine does.

use crate::app::*;
use crate::checking_frames::proofs;
use crate::fixture;
use crate::proof_calls::*;
use crate::pw_rom::{Ring, provable};
use crate::table;

/// The assertions loaded, so many that several of them use symbols a walk's tables reach.
const ASSERTIONS: usize = 12;

fn load(app: &mut App, a: usize) {
    let done = far(
        app,
        "far_fm_assertion",
        In {
            hl: a as u16,
            ..In::default()
        },
    );
    assert_eq!(done.status(), 0, "fm_assertion {a}");
}

/// What fm laid the loaded statements out with: the token records (symbol, width, flags) from the
/// start of the store to its end, and the cached width and flag bytes of each symbol they name.
fn laid_out(app: &mut App) -> (Vec<u8>, Vec<(u8, u8, u8)>) {
    let (start, end) = (app.label("FM_TOKENS"), word(app, "fv_tokp"));
    let records = spare_at(app, start, usize::from(end - start));
    assert!(!records.is_empty(), "a statement is loaded");
    let used: std::collections::BTreeSet<u8> = records.chunks(4).map(|r| r[0]).collect();
    let (w, f) = (spare(app, "FM_SYMW", 256), spare(app, "FM_SYMF", 256));
    let syms = used
        .into_iter()
        .map(|s| (s, w[usize::from(s)], f[usize::from(s)]))
        .collect();
    (records, syms)
}

#[test]
fn after_a_walk_overwrites_cached_widths_fm_drop_and_a_load_lay_the_statement_out_as_a_fresh_open_does()
 {
    let bytes = fixture::proofs();
    let (tc, ring) = (provable(&bytes), Ring::of(&bytes));
    let mut app = App::start(proofs());
    let mut fresh = App::start(proofs());
    let mut overwritten = 0;
    let (mut cases, mut refused) = (0, 0);
    for a in 0..ASSERTIONS {
        open(&mut fresh);
        load(&mut fresh, a);
        let want = laid_out(&mut fresh);
        assert!(
            want.1.iter().all(|&(_, _, f)| f & 0x80 != 0),
            "assertion {a}: a fresh load measured every symbol it uses: {want:?}"
        );
        for &n in &ring.theorems {
            open(&mut app);
            load(&mut app, a);
            let before = spare(&mut app, "FM_SYMW", 512);
            let walk = shape(&mut app, tc, n);
            assert!(
                [0, SYNTAX].contains(&walk.status()),
                "theorem {n}: status {}",
                walk.status()
            );
            if walk.status() != 0 {
                refused += 1;
                continue;
            }
            cases += 1;
            let after = spare(&mut app, "FM_SYMW", 512);
            let touched = |s: u8| {
                let s = usize::from(s);
                before[s] != after[s] || before[256 + s] != after[256 + s]
            };
            let hit = want.1.iter().any(|&(s, _, _)| touched(s));
            assert_eq!(find(&mut app).status(), 0, "find");
            assert_eq!(drop_walk(&mut app).status(), 0, "fm_drop");
            let cleared = spare(&mut app, "FM_SYMF", 256);
            assert!(
                cleared.iter().all(|&b| b & 0x80 == 0),
                "fm_drop cleared the flags"
            );
            load(&mut app, a);
            assert_eq!(
                laid_out(&mut app),
                want,
                "assertion {a} after the walk of theorem {n}"
            );
            overwritten += usize::from(hit);
        }
    }
    println!(
        "walks {cases}, refused as syntax {refused}, of which overwrote a used symbol's cached bytes {overwritten}"
    );
    assert_eq!((cases, refused, overwritten), (744, 0, 741));
}

const SYNTAX: u8 = 42;
const FILLERS: usize = 130;

/// The proofs' library with 130 more constants, each a syntax axiom of its own, and an axiom whose
/// statement names the last two, so that symbols 128 and over are measured and cached.
fn high_symbols() -> &'static Built {
    use std::sync::OnceLock;
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| {
        let names: Vec<String> = (0..FILLERS).map(|i| format!("F{i}")).collect();
        let mut src = fixture::proofs_source();
        src += &format!("$c {} $.\n", names.join(" "));
        for n in &names {
            src += &format!("w{n} $a wff {n} $.\n");
        }
        src += "ax-hi $a |- ( F129 -> ( F128 -> F0 ) ) $.\n";
        let library = crate::support::pack_all(&crate::support::parse(&src));
        let count = usize::from(table::header_of(&library).1);
        staged("pages-widths-high", &library, &[count])
    })
}

#[test]
fn fm_drop_clears_the_width_cache_of_symbols_128_and_over_after_a_load_and_after_a_walk() {
    let built = high_symbols();
    let bytes = built.library.as_ref().unwrap();
    assert!(usize::from(bytes[12]) + usize::from(bytes[13]) > 128 + 2);
    let (tc, ring) = (provable(bytes), Ring::of(bytes));
    let a = ring.labels.iter().position(|l| l == "ax-hi").unwrap();
    let mut fresh = App::start(built);
    open(&mut fresh);
    load(&mut fresh, a);
    let want = laid_out(&mut fresh);
    let high: Vec<u8> = want.1.iter().map(|s| s.0).filter(|&s| s >= 128).collect();
    assert_eq!(
        high.len(),
        2,
        "the statement names two symbols past 127: {want:?}"
    );
    let mut app = App::start(built);
    let mut cases = 0;
    let (mut walked, mut refused) = (0, 0);
    for n in std::iter::once(None).chain(ring.theorems.iter().take(30).map(|&n| Some(n))) {
        open(&mut app);
        load(&mut app, a);
        let flags = spare(&mut app, "FM_SYMF", 256);
        assert!(
            high.iter().all(|&s| flags[usize::from(s)] & 0x80 != 0),
            "measured and cached"
        );
        if let Some(n) = n {
            let status = shape(&mut app, tc, n).status();
            assert!(
                [0, SYNTAX].contains(&status),
                "theorem {n}: status {status}"
            );
            if status != 0 {
                refused += 1;
                continue;
            }
            assert_eq!(find(&mut app).status(), 0, "find");
            walked += 1;
        }
        assert_eq!(drop_walk(&mut app).status(), 0, "fm_drop");
        assert_eq!(
            spare(&mut app, "FM_SYMF", 256),
            vec![0; 256],
            "{n:?}: the cache is empty"
        );
        load(&mut app, a);
        assert_eq!(
            laid_out(&mut app),
            want,
            "{n:?}: laid out as a fresh open does"
        );
        cases += 1;
    }
    println!("{cases} cases, {walked} of them after a walk, {refused} refused as syntax");
    assert_eq!((walked, refused), (30, 0));
    assert_eq!(cases, 1 + walked);
}
