//! The waits around a tap, on the plain app and the stub OS with nothing between them: a key the
//! top screen ignores lets the shell come back to app_wait in a few milliseconds, well inside the
//! stub's rule that the same key is not taken again until five scans found no key down, so a tap
//! that does not wait for the OS to forget the key loses the next press.

use crate::built;
use mcemu::drive::{Count, DOWN, Driver, F3, Key, key_named, run_to_label};
use mcemu::script::BASE;
use mcemu::{Machine, STUB_ROM, Write};

const LIMIT: u32 = 60_000_000;
/// A ceiling on the T-states from DOWN's press to the shell's return to app_wait, which measure
/// 44,255.
const BACK_AT_REST: u32 = 45_000;

struct Rig {
    d: Driver,
    site: u16,
    wait: u16,
}

/// The app launched and settled, with a watch on scr_patch, which `scr_key` sets to 0 at its second
/// instruction (`ld (hl),0`, checked in the flash page) before anything else of the app writes it.
fn rig() -> Rig {
    let built = built::plain();
    let mut m = Machine::new(STUB_ROM).expect("the stub boots");
    m.install_app(&built.file, BASE).unwrap();
    m.launch(BASE).unwrap();
    let (wait, site) = (built.label("app_wait"), built.label("scr_key") + 5);
    assert_eq!(
        m.read_flash(BASE, usize::from(site - 0x4000), 2),
        [0x36, 0x00],
        "scr_key's write of scr_patch is at the site"
    );
    m.watch_writes(built.label("scr_patch"), 1);
    let mut d = Driver::new(m, BASE, wait);
    d.settle(LIMIT).expect("the app settles");
    Rig { d, site, wait }
}

impl Rig {
    /// How many times `scr_key` ran since the last call.
    fn entries(&mut self) -> usize {
        let physical = u32::from(BASE) * 0x4000 + u32::from(self.site - 0x4000);
        let writes: Vec<Write> = self.d.m.take_writes();
        writes
            .iter()
            .filter(|w| w.pc == self.site && w.pc_physical == physical)
            .count()
    }

    fn tap(&mut self, key: &Key, count: Option<Count>) {
        self.d.tap(key, count).expect("the tap ends");
    }
}

fn down() -> &'static Key {
    key_named("DOWN").unwrap()
}

#[test]
fn a_key_the_top_screen_ignores_tapped_twice_enters_scr_key_once_for_each_tap() {
    let mut r = rig();
    assert_eq!(r.entries(), 0, "the boot enters no scr_key");
    let start = r.d.m.clock();
    r.d.m.press_key(DOWN);
    r.d.m.resume(1);
    let wait = r.wait;
    run_to_label(&mut r.d.m, BASE, wait, LIMIT).expect("the shell comes back to app_wait");
    let back = r.d.m.clock().wrapping_sub(start);
    r.d.m.release_key(DOWN);
    println!("DOWN: the shell is back at app_wait {back} T-states after the press");
    assert_eq!(r.entries(), 1, "the probe's press entered scr_key");
    assert!(back < BACK_AT_REST, "{back} T-states");
    let mut fresh = rig();
    for tap in 1..=3 {
        fresh.tap(down(), None);
        assert_eq!(fresh.entries(), 1, "tap {tap}");
    }
}

#[test]
fn a_counted_tap_leaves_the_wait_for_the_os_to_the_next_tap_of_the_same_key() {
    let mut r = rig();
    let at = built::plain().label("scr_idle");
    let count = Count {
        at,
        n: 1,
        limit: LIMIT,
    };
    let f3 = key_named("F3").unwrap();
    assert_eq!(f3.scan, F3);
    r.tap(f3, Some(count));
    assert_eq!(r.entries(), 1, "the counted tap entered scr_key");
    assert!(!r.d.m.key_is_down(F3), "the key is up");
    r.tap(f3, None);
    r.d.settle(LIMIT).expect("the app settles");
    assert_eq!(r.entries(), 1, "the second F3 was taken");
}

#[test]
fn a_tap_that_fails_leaves_the_key_up() {
    let mut r = rig();
    let at = built::plain().label("scr_idle");
    let count = Count {
        at,
        n: 5,
        limit: LIMIT,
    };
    let err =
        r.d.tap(down(), Some(count))
            .expect_err("DOWN leaves no idle work");
    println!("{err}");
    assert!(!r.d.m.key_is_down(DOWN), "the key is up after the failure");
    let mut r = rig();
    let count = Count { at, n: 1, limit: 1 };
    let f3 = key_named("F3").unwrap();
    let err =
        r.d.tap(f3, Some(count))
            .expect_err("one T-state is too few");
    println!("{err}");
    assert!(!r.d.m.key_is_down(F3), "the key is up after the limit");
    let mut r = rig();
    let clear = key_named("CLEAR").unwrap();
    let err = r.d.tap(clear, None).expect_err("CLEAR leaves the app");
    println!("{err}");
    assert!(
        !r.d.m.key_is_down(clear.scan),
        "the key is up after the app left"
    );
}
