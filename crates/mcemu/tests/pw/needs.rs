//! What the statement pass needs that the walk's table does not keep, measured on the host from
//! the stored proofs: where a saved syntax step began, where a goal's float arguments end, and
//! what finding either costs. The figures come out as lines of text, one for each measure, that
//! needsfig.rs holds exactly.

use crate::claim::{Worst, nearest_rank};
use crate::host::{Table, mirror};
use crate::needsteps::Steps;
use crate::statement::Context;
use mcpack::library::{Assertion, Hypothesis, Library, Reference, Step};
use mcui::caps;
use std::collections::{BTreeSet, HashMap};

/// "median / p99 / worst (where)" of values with the place of each; the worst is the first to
/// reach the maximum.
pub fn dist(values: &[(usize, String)]) -> String {
    if values.is_empty() {
        return "none".to_string();
    }
    let mut sorted: Vec<usize> = values.iter().map(|v| v.0).collect();
    sorted.sort_unstable();
    let mut worst = Worst::default();
    for (v, at) in values {
        worst.see(*v, || at.clone());
    }
    let (m, p) = (sorted[sorted.len() / 2], nearest_rank(&sorted, 99));
    format!("{m} / {p} / {} ({})", worst.0, worst.1)
}

/// A goal that needs a float end: its steps from the first to its own, and where its float
/// arguments end, as a count of Number steps from the first.
struct Ended {
    at: String,
    floats: usize,
    essentials: usize,
    kinds: Vec<u16>,
    ends: usize,
}

fn mix(h: u64, v: u16) -> u64 {
    (h ^ (u64::from(v) + 1)).wrapping_mul(0x100_0000_01b3)
}

/// The prefixes of `kinds` of each length, as hashes.
fn prefixes(floats: usize, essentials: usize, kinds: &[u16]) -> Vec<u64> {
    let mut h = mix(mix(0xcbf2_9ce4_8422_2325, floats as u16), essentials as u16);
    let mut out = vec![h];
    for &k in kinds {
        h = mix(h, k);
        out.push(h);
    }
    out
}

/// How many goals a skim that decides from the kinds of the steps it has read, and the next
/// `ahead` of them, would stop early on or fail to stop on, and the smallest such pair.
fn collisions(ended: &[Ended], ahead: usize) -> (usize, String) {
    let key = |e: &Ended, at: usize, h: &[u64]| {
        let to = (at + ahead).min(e.kinds.len());
        (h[at], e.kinds[at..to].to_vec())
    };
    let mut stops: HashMap<(u64, Vec<u16>), usize> = HashMap::new();
    let hashes: Vec<Vec<u64>> = ended
        .iter()
        .map(|e| prefixes(e.floats, e.essentials, &e.kinds))
        .collect();
    for (x, e) in ended.iter().enumerate() {
        stops.entry(key(e, e.ends, &hashes[x])).or_insert(x);
    }
    let (mut count, mut least) = (0, None::<(usize, usize, usize, usize)>);
    for (y, e) in ended.iter().enumerate() {
        let hit = (1..e.ends).find_map(|q| stops.get(&key(e, q, &hashes[y])).map(|&x| (x, q)));
        if let Some((x, q)) = hit {
            count += 1;
            let size = e.ends;
            if least.is_none_or(|(_, _, s, _)| size < s) {
                least = Some((x, y, size, q));
                let (a, b) = (&ended[x], e);
                assert_eq!(a.floats, b.floats, "the same record shape");
                assert_eq!(a.kinds[..q], b.kinds[..q], "the same steps up to the stop");
            }
        }
    }
    let pair = least.map_or(String::new(), |(x, y, _, q)| {
        let (a, b) = (&ended[x], &ended[y]);
        let to = (q + ahead).min(b.kinds.len());
        format!(
            "{} stops where {} goes on: {} floats, {} essentials, steps {:?} then {:?}, the first {} of {}",
            a.at,
            b.at,
            b.floats,
            b.essentials,
            &b.kinds[..q],
            &b.kinds[q..to],
            q,
            b.ends
        )
    });
    (count, pair)
}

/// Each cap of the walk, by the model's constants. A proof over a cap is refused.
const CAPS: [(&str, usize); 7] = [
    ("goals", caps::MAX_GOALS),
    ("links", caps::MAX_LINKS),
    ("subgoals", caps::MAX_SUBGOALS),
    ("references", caps::MAX_REFS),
    ("stack", caps::MAX_STACK_ENTRIES),
    ("saves", caps::MAX_SAVED_STEPS),
    ("hypotheses", caps::MAX_THEOREM_HYPOTHESES),
];

/// Tokens a view loads, over which it overwrites a tail of FM_TOKENS from this many records.
const TOKENS: [usize; 6] = [256, 384, 448, 512, 640, 768];

fn height(library: &Library, a: &Assertion) -> usize {
    let (mut now, mut most) = (0usize, 0usize);
    for step in &a.proof {
        if let Step::Number(k) = *step {
            let takes = match k
                .checked_sub(a.hypotheses.len())
                .and_then(|r| a.references.get(r))
            {
                Some(Reference::Assertion(j)) => library.assertions[*j].hypotheses.len(),
                _ => 0,
            };
            now = now - takes + 1;
            most = most.max(now);
        }
    }
    most
}

type Pairs = Vec<(usize, String)>;

/// Everything measured of one library, as lines.
pub fn measure(bytes: &[u8]) -> Vec<String> {
    let library = mcpack::library::decode(bytes).expect("it decodes");
    let ctx = Context::new(&library);
    let mut out: Vec<String> = Vec::new();
    let mut put = |name: &str, value: String| out.push(format!("{name}: {value}"));
    let mut proofs = 0;
    let (mut all, mut syntax, mut refd, mut direct): (Pairs, Pairs, Pairs, Pairs) =
        Default::default();
    let (mut per_goal, mut per_direct, mut saved_bytes): (Pairs, Pairs, Pairs) = Default::default();
    let (mut inside, mut skim_miss): (Pairs, Pairs) = Default::default();
    let mut early_stop = 0;
    let (mut need_per_proof, mut end_bytes, mut skim_a, mut skim_all, mut full): (
        Pairs,
        Pairs,
        Pairs,
        Pairs,
        Pairs,
    ) = Default::default();
    let (mut views, mut v_reach, mut v_skim, mut v_passes, mut v_ranges, mut v_build, mut v_total) =
        <(Pairs, Pairs, Pairs, Pairs, Pairs, Pairs, Pairs)>::default();
    let (mut v_tokens, mut v_levels, mut walked): (Pairs, Pairs, Pairs) = Default::default();
    let mut measured: Vec<Pairs> = vec![Vec::new(); 7];
    let (mut built, mut no_floats, mut no_essentials, mut needing) = (0, 0, 0, 0);
    let (mut over_255, mut table_misses, mut class_a, mut class_b) = (0, 0, 0, 0);
    let (mut hybrid_zero, mut float_after_essential, mut saved_over_255) = (0, 0, 0);
    let (mut referenced_syntax, mut statements_most) = (0, 0);
    let mut ended: Vec<Ended> = Vec::new();
    for (n, a) in library
        .assertions
        .iter()
        .enumerate()
        .filter(|(_, a)| a.theorem)
    {
        let Some(table): Option<Table> = mirror(&library, bytes, n) else {
            continue;
        };
        proofs += 1;
        let proof = ctx.proof(bytes, n, &table.rows);
        let mut st = Steps::new(&proof, a);
        let label = a.label.clone();
        let saves = proof.saved.len();
        let syntax_saves = proof.saved.iter().filter(|s| !s.goal).count();
        let measures = [
            table.rows.len(),
            usize::from(table.links),
            table
                .rows
                .iter()
                .map(|r| r.subgoals.len())
                .max()
                .unwrap_or(0),
            a.references.len(),
            height(&library, a),
            saves,
            a.hypotheses.len(),
        ];
        for (list, m) in measured.iter_mut().zip(measures) {
            list.push((m, label.clone()));
        }
        // What each goal needs: the tokens of its statement, and for a goal built from steps
        // where its float arguments end and which saved steps they reach.
        let last = table.rows.len() - 1;
        let mut tokens: Vec<usize> = Vec::new();
        let mut passes: Vec<Option<(usize, usize, usize)>> = Vec::new();
        let mut reached: BTreeSet<usize> = BTreeSet::new();
        let mut named: BTreeSet<usize> = BTreeSet::new();
        let mut need = 0;
        for (g, row) in table.rows.iter().enumerate() {
            let at = format!("{label} {g}");
            if row.by & 0x8000 != 0 {
                let h = ctx
                    .hypothesis(n, usize::from(row.by & 0x7FFF))
                    .expect("a tree");
                tokens.push(h.tokens.len() + 1);
                passes.push(None);
                continue;
            }
            let built_goal = ctx.replacement(&proof, row).expect("a tree");
            if g == last {
                tokens.push(ctx.root(n).expect("a tree").tokens.len() + 1);
                passes.push(None);
                continue;
            }
            tokens.push(built_goal.tokens.len() + 1);
            built += 1;
            let record = &library.assertions[usize::from(row.by)];
            let floats = ctx.floats(usize::from(row.by)).len();
            let essentials = record.hypotheses.len() - floats;
            let first_float_after = record
                .hypotheses
                .iter()
                .skip_while(|h| matches!(h, Hypothesis::Float { .. }))
                .any(|h| matches!(h, Hypothesis::Float { .. }));
            float_after_essential += usize::from(first_float_after);
            let (from, to) = (proof.index(row.begin), proof.index(row.step));
            let end = built_goal.trace.end;
            let first: BTreeSet<usize> = st.names(from, end).into_iter().collect();
            let levels = st.levels(&first);
            let reach: BTreeSet<usize> = levels.iter().flatten().copied().collect();
            let listed = st.count(from, end);
            let exec = st.run(from, end);
            per_goal.push((reach.len(), at.clone()));
            per_direct.push((first.len(), at.clone()));
            walked.push((exec, at.clone()));
            reached.extend(&reach);
            named.extend(&first);
            if floats == 0 {
                no_floats += 1;
            } else if essentials == 0 {
                no_essentials += 1;
            } else {
                needing += 1;
                need += 1;
                let bytes = usize::from(st.addr[end] - st.addr[from]);
                end_bytes.push((bytes, at.clone()));
                over_255 += usize::from(bytes > 255);
                full.push((st.count(from, to), at.clone()));
                let first_sub = row
                    .subgoals
                    .first()
                    .map(|&s| table.rows[usize::from(s)].begin);
                let begins_after = first_sub.is_some_and(|b| proof.index(b) >= from);
                table_misses += usize::from(!begins_after);
                if begins_after {
                    let next = (end..=to).find(|&j| matches!(proof.steps[j], Step::Number(_)));
                    let b = proof.index(first_sub.unwrap());
                    assert_eq!(Some(b), next, "{at}: begins at the end");
                }
                let skim = st.skim(from, to, floats);
                let kinds = st.kinds(from, to);
                let ends = st.count(from, end);
                match skim {
                    Some((stop, read)) => {
                        assert_eq!(stop, end, "{at}: the skim stops at the float end");
                        class_a += 1;
                        skim_a.push((read, at.clone()));
                        let cost = if begins_after { 0 } else { read };
                        if !begins_after {
                            skim_miss.push((read, at.clone()));
                        }
                        hybrid_zero += usize::from(begins_after);
                        skim_all.push((cost, at.clone()));
                    }
                    None => {
                        let next = (end..=to)
                            .find(|&j| matches!(proof.steps[j], Step::Number(_)))
                            .expect("a step");
                        assert!(proof.takes[next] == 0 && !proof.makes_goal[next], "{at}");
                        assert!(
                            begins_after,
                            "{at}: only a syntax start is left to the table"
                        );
                        class_b += 1;
                        hybrid_zero += 1;
                        skim_all.push((0, at.clone()));
                    }
                }
                ended.push(Ended {
                    at: at.clone(),
                    floats,
                    essentials,
                    kinds,
                    ends,
                });
            }
            passes.push(Some((from, end, listed)));
        }
        need_per_proof.push((need, label.clone()));
        all.push((saves, label.clone()));
        syntax.push((syntax_saves, label.clone()));
        refd.push((reached.len(), label.clone()));
        direct.push((named.len(), label.clone()));
        referenced_syntax += reached.len();
        for &s in &reached {
            let saved = &proof.saved[s];
            assert!(!saved.goal, "a float argument names a syntax step");
            let bytes = usize::from(st.addr[saved.marker] - st.addr[saved.start]);
            saved_over_255 += usize::from(bytes > 255);
            saved_bytes.push((bytes, label.clone()));
            let (markers, early) = st.inside(s);
            early_stop += usize::from(early);
            inside.push((markers, label.clone()));
        }
        // A view is a goal and its subgoals.
        for (g, row) in table.rows.iter().enumerate() {
            let at = format!("{label} {g}");
            let mut members: Vec<usize> = vec![g];
            members.extend(row.subgoals.iter().map(|&s| usize::from(s)));
            statements_most = statements_most.max(members.len());
            v_tokens.push((members.iter().map(|&m| tokens[m]).sum(), at.clone()));
            let mut first: BTreeSet<usize> = BTreeSet::new();
            let (mut skim, mut build) = (0, 0);
            for &m in &members {
                let Some((from, end, listed)) = &passes[m] else {
                    continue;
                };
                skim += listed;
                build += st.run(*from, *end);
                first.extend(st.names(*from, *end));
            }
            let levels = st.levels(&first);
            let (mut arity, mut ranges) = (0, 0);
            for level in &levels {
                let marker = level.iter().map(|&s| proof.saved[s].marker).max().unwrap();
                arity += st.numbers[marker];
                ranges += level
                    .iter()
                    .map(|&s| st.count(proof.saved[s].start, proof.saved[s].marker))
                    .sum::<usize>();
            }
            let reach: usize = levels.iter().map(Vec::len).sum();
            views.push((1, at.clone()));
            v_reach.push((reach, at.clone()));
            v_skim.push((skim, at.clone()));
            v_passes.push((arity, at.clone()));
            v_ranges.push((ranges, at.clone()));
            v_build.push((build, at.clone()));
            v_levels.push((levels.len(), at.clone()));
            v_total.push((skim + arity + ranges + build, at));
        }
    }
    put("proofs", proofs.to_string());
    put("save markers a proof", dist(&all));
    put("save markers a proof, a syntax step", dist(&syntax));
    put("syntax steps a goal's floats name, a proof", dist(&direct));
    put("syntax steps some goal reaches, a proof", dist(&refd));
    put("syntax steps one goal names", dist(&per_direct));
    put("syntax steps one goal reaches", dist(&per_goal));
    put("goals built from steps", built.to_string());
    put("of them with no float", no_floats.to_string());
    put(
        "of them with floats and no essential",
        no_essentials.to_string(),
    );
    put("of them needing a float end", needing.to_string());
    put(
        "a float after an essential",
        float_after_essential.to_string(),
    );
    put("goals needing a float end, a proof", dist(&need_per_proof));
    put(
        "referenced syntax steps, all proofs",
        referenced_syntax.to_string(),
    );
    put("bytes of a referenced saved entry", dist(&saved_bytes));
    put("of them over 255", saved_over_255.to_string());
    put("save markers inside a referenced entry", dist(&inside));
    put(
        "entries a first-marker stop ends early",
        early_stop.to_string(),
    );
    put("bytes from first step to float end", dist(&end_bytes));
    put("of them over 255", over_255.to_string());
    put(
        "float end not the first subgoal's begin",
        table_misses.to_string(),
    );
    put("the skim ends at the float end, goals", class_a.to_string());
    put("the skim cannot tell, goals", class_b.to_string());
    put("skim steps where it stops", dist(&skim_a));
    put("skim steps, the table's begin first", dist(&skim_all));
    put("skim steps, goals the table misses", dist(&skim_miss));
    put("hybrid answered by the table", hybrid_zero.to_string());
    put("steps from first step to own, the full skim", dist(&full));
    put("steps built with begins known, a goal", dist(&walked));
    for ahead in [0, 1] {
        let (count, pair) = collisions(&ended, ahead);
        put(
            &format!("goals a skim reading {ahead} ahead gets wrong"),
            count.to_string(),
        );
        put(&format!("smallest of them, {ahead} ahead"), pair);
    }
    put("views", views.len().to_string());
    put("statements most in a view", statements_most.to_string());
    put("tokens loaded for a view", dist(&v_tokens));
    put("syntax steps one view reaches", dist(&v_reach));
    put("view: skim of the floats", dist(&v_skim));
    put("view: arity passes", dist(&v_passes));
    put("view: skims of saved entries", dist(&v_ranges));
    put("view: builds", dist(&v_build));
    put("view: passes over the proof", dist(&v_levels));
    put("view: total steps", dist(&v_total));
    let worst_total = v_total.iter().map(|v| v.0).max().unwrap();
    let at_worst = v_total.iter().position(|v| v.0 == worst_total).unwrap();
    put(
        "view: passes at the worst total",
        v_levels[at_worst].0.to_string(),
    );
    for t in TOKENS {
        let n = v_tokens.iter().filter(|v| v.0 > t).count();
        put(&format!("views over {t} tokens"), n.to_string());
    }
    for (list, (name, cap)) in measured.iter().zip(CAPS) {
        let worst = list.iter().map(|v| v.0).max().unwrap();
        put(&format!("cap {name}"), dist(list));
        let over = |t: usize| list.iter().filter(|v| v.0 > t).count();
        put(
            &format!("proofs over {} {name}", worst.saturating_sub(1)),
            over(worst.saturating_sub(1)).to_string(),
        );
        put(
            &format!("proofs over {cap} {name}"),
            over(cap).to_string(),
        );
    }
    out
}
