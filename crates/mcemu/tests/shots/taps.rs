//! A key tapped twice in a row, which the OS takes once unless the second press waits for it to
//! forget the first: the app on the stub OS against the host model.

use crate::built;
use crate::model;
use crate::pic;
use crate::rig::*;

/// The model's frame of the last shot of `text` on `built`.
fn model_frame(text: &str, built: &built::Built) -> Vec<bool> {
    let lines = mcemu::script::parse(text).expect("the script parses");
    model::frames(built, &lines, 0).pop().expect("a shot").1
}

/// The frame of the shot named `last` when `text` runs on `built`.
fn app_frame(name: &str, text: &str, built: &built::Built) -> Vec<bool> {
    let ran = run_script(
        name,
        text,
        &install(&format!("{name}-app"), built),
        &[],
        false,
    );
    assert_eq!(ran.out.code, 0, "{}", ran.out.stderr);
    let files = ran.after.expect("the output directory is there");
    pic::screen(
        &files
            .iter()
            .find(|(n, _)| n == "last.png")
            .expect("last.png")
            .1,
        4,
    )
}

#[test]
fn a_key_tapped_twice_lands_where_the_model_does_after_two_presses() {
    let built = built::with_library();
    let (one, two) = ("enter\ndown\nshot last\n", "enter\ndown\ndown\nshot last\n");
    let (once, twice) = (model_frame(one, built), model_frame(two, built));
    assert_ne!(once, twice, "a second press moves the cursor");
    let scripts = [
        ("taps-count", "enter\ndown 2\nshot last\n"),
        ("taps-lines", two),
        (
            "taps-after",
            "enter\ndown\nshot first after 1 idle\ndown\nshot last\n",
        ),
    ];
    for (name, text) in scripts {
        assert!(
            app_frame(name, text, built) == twice,
            "{name}: the cursor is not where two presses leave it"
        );
    }
}
