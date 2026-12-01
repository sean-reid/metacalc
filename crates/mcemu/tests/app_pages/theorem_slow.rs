//! A probe of the one slow key on the theorem screen: UP from hidden node 63 of the fixture's longest
//! statement, with and without the ENTER before it, traced by routine on the stub OS. Ignored in the
//! default run.

use crate::app::*;
use crate::list_rig::Lister;
use crate::profile::*;
use crate::shellrig::*;
use crate::theorem_cases::most_hidden_foldable;
use crate::theorem_keys::{cursor, onto_a_hidden_node};
use crate::theorem_rig::*;
use mcui::Key;

/// The walker on node 63, with ENTER pressed first when `enter`, on the reference OS when `rom`.
fn on_node_63(enter: bool, rom: bool) -> Walker {
    let built = crate::built::with_library();
    let (n, _) = most_hidden_foldable(&lib_of(built));
    let mut walker = if rom {
        let mut list = Lister::on_rom_of(built, 0);
        list.open_on_rom();
        let mut walker = Walker::new(list, 0, built);
        walker.gap = 600_000;
        walker.goto(n);
        walker.hold_preview();
        walker.open();
        walker
    } else {
        Walker::at(built, None, 0, n)
    };
    onto_a_hidden_node(&mut walker, 13);
    assert_eq!(cursor(&walker), (0, 63));
    if enter {
        assert!(!walker.press(ENTER, Key::Enter));
    }
    walker
}

fn traced_key(walker: &mut Walker, what: &str) {
    let names = Names::of(walker.built);
    let app = &mut walker.list.run.shell.app;
    let (stack, count) = (app.label("SCR_STACK"), app.label("SCR_COUNT"));
    let depth = u16::from(app.peek(count, 1)[0]);
    let frame = stack + 16 * (depth - 1);
    let t = trace(
        app,
        app.label("theorem_key"),
        In {
            a: 1,
            hl: frame,
            ..In::default()
        },
    );
    let p = profile(&names, &t);
    println!("TRACE {what}: status {}, {} T-states", t.status, p.total);
    let mut rows: Vec<_> = p.by_name.iter().filter(|(_, v)| v.1 >= 4_000).collect();
    rows.sort_by_key(|(_, v)| std::cmp::Reverse(v.1));
    for (name, (calls, incl, own)) in rows.into_iter().take(30) {
        println!("TRACE {what}:   {name:24} {calls:4} calls {incl:8} inclusive {own:8} own");
    }
}

#[test]
#[ignore = "probe: prints the figures"]
fn probe_the_slow_key() {
    for rom in [false, true] {
        let os = if rom { "ROM" } else { "stub" };
        let mut walker = on_node_63(true, rom);
        assert!(!walker.press(UP, Key::Up));
        println!("COST {os} with ENTER: {}", quiet_keys().2);
        assert!(!walker.press(UP, Key::Up));
        println!(
            "COST {os} next UP: {} (cursor {:?})",
            quiet_keys().2,
            cursor(&walker)
        );
        let mut walker = on_node_63(false, rom);
        assert!(!walker.press(UP, Key::Up));
        println!("COST {os} without ENTER: {}", quiet_keys().2);
        traced_key(&mut on_node_63(true, rom), &format!("{os} with ENTER"));
        traced_key(&mut on_node_63(false, rom), &format!("{os} without ENTER"));
    }
}
