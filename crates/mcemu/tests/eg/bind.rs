use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::rig::*;
use crate::start::SRC;
use crate::state::State;
use crate::support::*;
use mcedit::{Act, Catalog};
use mcpack::mm::Grammar;

/// A step that leaves two unbound unknowns bound to each other: the id each resolves to says
/// which side the unification bound, and the model's side is the left.
#[test]
fn a_pair_of_unbound_unknowns_resolves_to_the_id_the_model_binds_it_to() {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&library));
    let mirror = Mirror::new(&db, catalog.clone(), &library);
    for base in [WS_BELOW, WS_ABOVE] {
        let mut both = Both::start(&library, base, &mirror, "bk").unwrap();
        let mp = db.find("ax-mp").unwrap();
        let k = db.find("ax-k").unwrap();
        let (status, error) = both.step(0, Act::Apply(mp));
        assert_eq!((status, error), (OK, None));
        both.compare("bk after ax-mp");
        let (status, error) = both.step(2, Act::Apply(k));
        assert_eq!((status, error), (OK, None));
        both.compare("bk after ax-k");
        let st = State::read(&mut both.eg);
        let unbound: Vec<usize> = (0..st.unknowns())
            .filter(|&m| st.unknown(m).0 == 0)
            .collect();
        let to_unknown: Vec<usize> = (0..st.unknowns())
            .filter(|&m| {
                let at = st.unknown(m).0;
                at != 0 && st.ws[at] == 0xFF
            })
            .collect();
        assert_eq!(unbound.len(), 1, "one unknown is the end of the chain");
        assert_eq!(to_unknown.len(), 1, "one unknown is bound to the other");
        let id = to_unknown[0];
        let at = st.unknown(id).0;
        assert_eq!(usize::from(st.ws[at + 1]), unbound[0]);
        assert!(id < unbound[0], "the left (older) unknown is the one bound");
    }
}
