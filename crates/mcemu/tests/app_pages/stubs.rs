//! Every far entry on the entry page lands on the routine it is named for, on the page that
//! routine is on.

use crate::app::*;
use crate::realos::BASE;
use crate::rig::model_rows;
use crate::support::decoded;
use crate::ui_support::{pack, same_frame};
use mcui::canvas::{Canvas, GUTTER, STATEMENT_WIDTH, text_width};
use mcui::expr::Expr;
use mcui::fold::{Fit, Folds, fit, fit_one, fitted, layout};

/// The far call's own labels, which are not stubs.
const FAR_CALL_NAMES: [&str; 18] = [
    "a",
    "call",
    "cross",
    "end",
    "init",
    "jump",
    "next",
    "pad",
    "page0",
    "page1",
    "page2",
    "page3",
    "pg",
    "ram_declared",
    "table",
    "table_end",
    "vars",
    "vars_size",
];

/// The entries the app names `far_<routine>` for: the canvas and fm on the draw page, the reader and
/// the proof walk on the data page, the kernel and the check job on the kernel page. Every other
/// `far_` label must be one of the far call's own.
fn stubs(built: &Built) -> Vec<(String, &'static str)> {
    let mut found = Vec::new();
    for line in built.labels.lines() {
        let Some((key, _)) = line.split_once(" = ") else {
            continue;
        };
        let name = key.to_ascii_lowercase();
        let Some(routine) = name.strip_prefix("far_") else {
            continue;
        };
        let far = match routine.split('_').next().unwrap() {
            "ui" | "fm" => "far_page1",
            "lib" | "pw" => "far_page2",
            "kernel" | "check" => "far_page3",
            _ if FAR_CALL_NAMES.contains(&routine) => continue,
            _ => panic!("the label {name} is neither a stub nor one of the far call's own"),
        };
        found.push((routine.to_string(), far));
    }
    found
}

/// The number of stubs the lists write: the lines that call FAR_DRAW_ENTRY and FAR_DATA_ENTRY.
fn listed() -> usize {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src");
    ["far_draw.inc", "far_reader.inc"]
        .iter()
        .map(|file| {
            std::fs::read_to_string(dir.join(file))
                .unwrap()
                .lines()
                .filter(|l| {
                    ["FAR_DRAW_ENTRY(", "FAR_DATA_ENTRY("]
                        .iter()
                        .any(|entry| l.starts_with(entry))
                })
                .count()
        })
        .sum()
}

/// The routines the entry page reaches through far_page3, written here and not read from
/// far_kernel.inc and far_check.inc.
const KERNEL_STUBS: [&str; 5] = [
    "check_begin",
    "check_crc_step",
    "check_end",
    "check_step",
    "kernel_reset",
];

/// The stubs standing on the kernel page for the check job, `ckfar_<routine>`, and the far entry
/// each goes through: the store is on the entry page, the reader on the data page.
const JOB_STUBS: [(&str, &str); 11] = [
    ("store_has", "far_page0"),
    ("store_open", "far_page0"),
    ("store_get_next", "far_page0"),
    ("store_count_ends", "far_page0"),
    ("store_count_to", "far_page0"),
    ("store_set_next", "far_page0"),
    ("store_next_zero", "far_page0"),
    ("store_all_ones", "far_page0"),
    ("store_set", "far_page0"),
    ("lib_read", "far_page2"),
    ("lib_assertion_count", "far_page2"),
];

/// The kernel assembled with the cross-page call before it and no other page, from the same
/// source and the same origin as the app's page 3 (tests/routines/kernel_placed.z80).
const KERNEL_PLACED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/kernel_placed.bin"));
/// The bytes of each routine compared.
const ROUTINE_BYTES: usize = 32;

#[test]
fn every_far_entry_loads_its_routine_and_jumps_to_that_routines_page() {
    for built in [plain(), with_library()] {
        let pages = mcemu::decode_app(&built.file).unwrap();
        let page0 = &pages[0];
        let all = stubs(built);
        let through_kernel: Vec<&str> = all
            .iter()
            .filter(|(_, far)| *far == "far_page3")
            .map(|(routine, _)| routine.as_str())
            .collect();
        let mut named = through_kernel.clone();
        named.sort_unstable();
        let expected: &[&str] = if built.library.is_some() {
            &KERNEL_STUBS
        } else {
            &["kernel_reset"]
        };
        assert_eq!(named, expected, "the stubs that go through far_page3");
        assert_eq!(
            all.len() - expected.len(),
            listed(),
            "a stub for every line of the draw and data lists"
        );
        for (routine, far) in all {
            let at = usize::from(built.label(&format!("far_{routine}")) - 0x4000);
            let [t0, t1] = built.label(&routine).to_le_bytes();
            let [j0, j1] = built.label(far).to_le_bytes();
            assert_eq!(
                page0[at..at + 7],
                [0xDD, 0x21, t0, t1, 0xC3, j0, j1],
                "far_{routine}"
            );
            if far == "far_page3" && routine.starts_with("check_") {
                let routine_at = usize::from(built.label(&routine) - 0x4000);
                let code = |page: u8| {
                    &pages[usize::from(BASE - page)][routine_at..routine_at + ROUTINE_BYTES]
                };
                assert_ne!(
                    code(KERNEL_PAGE),
                    [0; ROUTINE_BYTES],
                    "{routine} has code on the kernel page"
                );
                assert_ne!(
                    code(KERNEL_PAGE),
                    code(DATA_PAGE),
                    "{routine}'s address on the data page is other code"
                );
            } else if far == "far_page3" {
                let routine_at = usize::from(built.label(&routine) - 0x4000);
                let code = |page: u8| {
                    &pages[usize::from(BASE - page)][routine_at..routine_at + ROUTINE_BYTES]
                };
                let own = &KERNEL_PLACED[routine_at..routine_at + ROUTINE_BYTES];
                assert_ne!(
                    own, [0; ROUTINE_BYTES],
                    "{routine} has code in the kernel image"
                );
                assert_eq!(
                    code(KERNEL_PAGE),
                    own,
                    "{routine} on the kernel page is the kernel's own bytes"
                );
                assert_ne!(
                    code(DATA_PAGE),
                    own,
                    "{routine}'s address on the data page is other code"
                );
            }
        }
    }
}

/// Every stub of the check job on the kernel page loads its routine and jumps to the far entry of the
/// routine's page, and no routine of the job is called off its page by another way.
#[test]
fn every_stub_of_the_check_job_loads_its_routine_and_jumps_to_that_routines_page() {
    let built = with_library();
    let pages = mcemu::decode_app(&built.file).unwrap();
    let page3 = &pages[usize::from(BASE - KERNEL_PAGE)];
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src");
    let listed = std::fs::read_to_string(dir.join("far_job.inc"))
        .unwrap()
        .lines()
        .filter(|l| l.starts_with("FAR_ENTRY_ENTRY(") || l.starts_with("FAR_DATA_ENTRY("))
        .count();
    assert_eq!(listed, JOB_STUBS.len(), "a stub for every line of the list");
    let ours = built
        .labels
        .lines()
        .filter_map(|line| line.split_once(" = "))
        .filter(|(key, _)| key.to_ascii_lowercase().starts_with("ckfar_"))
        .count();
    assert_eq!(
        ours,
        JOB_STUBS.len(),
        "the labels the job's stubs are named by"
    );
    for (routine, far) in JOB_STUBS {
        let at = usize::from(built.label(&format!("ckfar_{routine}")) - 0x4000);
        let [t0, t1] = built.label(routine).to_le_bytes();
        let [j0, j1] = built.label(far).to_le_bytes();
        assert_eq!(
            page3[at..at + 7],
            [0xDD, 0x21, t0, t1, 0xC3, j0, j1],
            "ckfar_{routine}"
        );
    }
}

/// The first assertion's conclusion as the host model's `Expr`.
fn first_conclusion(library: &[u8]) -> Expr {
    conclusions(library).next().unwrap()
}

/// Every assertion's conclusion as the host model's `Expr`, in order.
fn conclusions(library: &[u8]) -> impl Iterator<Item = Expr> {
    let status = vec![mcui::Status::Unchecked; decoded(library).assertions.len()];
    let installed = mcui::data::Installed {
        name: "library".into(),
        bytes: library.to_vec(),
    };
    let lib = mcui::data::Lib::new(installed, status).expect("the model loads the library");
    (0..decoded(library).assertions.len()).map(move |n| lib.statement(n).conclusion.clone())
}

/// Calls the draw page's routines the shell never calls, from the entry page, and checks what only
/// they give: the loaded statement's rows and token count, a text's width. A RAM driver makes the
/// calls, after the app has drawn its Libraries screen.
#[test]
fn the_far_entries_the_shell_never_calls_reach_their_routines_by_a_ram_driver() {
    let built = with_library();
    let library = built.library.as_ref().unwrap();
    let first = &decoded(library).assertions[0];
    let mut app = App::start(built);

    let load = app.far("far_fm_assertion", In::default());
    assert_eq!(load.status(), 0);
    let select = app.far(
        "far_fm_select",
        In {
            de: 0xFF,
            ..In::default()
        },
    );
    assert_eq!(select.status(), 0);
    assert_eq!(usize::from(select.regs.bc >> 8), first.conclusion.len());

    let rows = app.far(
        "far_fm_rows",
        In {
            de: (STATEMENT_WIDTH as u16) << 8,
            ..In::default()
        },
    );
    assert_eq!(rows.status(), 0);
    assert_eq!(
        usize::from(rows.regs.bc >> 8),
        model_rows(&first.conclusion, STATEMENT_WIDTH)
    );

    let nodes = app.far("far_fm_nodes", In::default());
    assert_eq!(nodes.status(), 0);
    assert_eq!(
        usize::from(nodes.regs.bc >> 8),
        first_conclusion(library).len(),
        "the nodes of the first conclusion, which fm_rows does not give"
    );

    let text = crate::ui_support::table().encode("metacalc");
    app.poke(0xB000, &text);
    let width = app.far(
        "far_ui_text_width",
        In {
            hl: 0xB000,
            ..In::default()
        },
    );
    assert_eq!(usize::from(width.regs.hl), text_width("metacalc"));
    assert_eq!(width.page, BASE);
}

/// A fold set and a cursor asked for from the entry page: fm_fold and fm_folded answer for the
/// node in E, and fm_cursor takes the node in A, which the far call carries across the pages, for
/// the draw that follows.
#[test]
fn a_fold_and_a_cursor_asked_for_from_the_entry_page_draw_as_the_model_does() {
    let built = with_library();
    let (n, expr, node) = conclusions(built.library.as_ref().unwrap())
        .enumerate()
        .find_map(|(n, expr)| {
            let node = (1..expr.len()).find(|&node| expr.foldable(node))?;
            Some((n, expr, node))
        })
        .expect("a conclusion with a foldable node below its root");
    let mut folds = Folds::none(&expr);
    folds.toggle(&expr, node);
    let mut app = App::start(built);

    let loaded = app.far(
        "far_fm_assertion",
        In {
            hl: n as u16,
            ..In::default()
        },
    );
    assert_eq!(loaded.status(), 0);
    let select = app.far(
        "far_fm_select",
        In {
            de: 0xFF,
            ..In::default()
        },
    );
    assert_eq!(select.status(), 0);
    let fold = app.far(
        "far_fm_fold",
        In {
            de: (1 << 8) | node as u16,
            ..In::default()
        },
    );
    assert_eq!(fold.status(), 0);
    assert_eq!(fold.regs.bc >> 8, 1, "the flag of node {node} changed");
    let folded = app.far(
        "far_fm_folded",
        In {
            de: node as u16,
            ..In::default()
        },
    );
    assert_eq!(folded.status(), 0);
    assert_eq!(folded.regs.bc >> 8, 0b011, "folded, foldable, not hidden");

    let place = In {
        hl: 1,
        de: ((STATEMENT_WIDTH as u16) << 8) | GUTTER as u16,
        bc: (1 << 8) | 7,
        ..In::default()
    };
    let cursor = app.far(
        "far_fm_cursor",
        In {
            a: node as u8,
            ..In::default()
        },
    );
    assert_eq!(cursor.status(), 0);
    assert_eq!(cursor.page, BASE);
    app.far("far_ui_clear", In::default());
    assert_eq!(app.far("far_fm_draw", place).status(), 0);
    let marked = app.frame();

    let laid = layout(&expr, &folds, STATEMENT_WIDTH);
    let mut bare = Canvas::default();
    bare.layout(&laid, GUTTER, 1, 1..7);
    let plain = pack(&bare.into_bitmap());
    let mut canvas = Canvas::default();
    canvas.layout(&laid, GUTTER, 1, 1..7);
    canvas.cursor(&laid.cursor(&expr, node), GUTTER, 1, 1..7);
    let want = pack(&canvas.into_bitmap());
    assert_ne!(want, plain, "the cursor of node {node} shows in the window");
    same_frame("the folded statement and its cursor", &marked, &want);

    let none = app.far(
        "far_fm_cursor",
        In {
            a: 0xFF,
            ..In::default()
        },
    );
    assert_eq!(none.status(), 0);
    app.far("far_ui_clear", In::default());
    assert_eq!(app.far("far_fm_draw", place).status(), 0);
    same_frame("the folded statement with no cursor", &app.frame(), &plain);
}

/// fm_fit asked from the entry page for an assertion whose hypotheses fold, then each statement
/// drawn where the theorem screen puts it: the frame is the model's.
#[test]
fn fm_fit_asked_from_the_entry_page_folds_the_assertion_as_the_theorem_screen_does() {
    let built = with_library();
    let bytes = built.library.as_ref().unwrap();
    let status = vec![mcui::Status::Unchecked; decoded(bytes).assertions.len()];
    let installed = mcui::data::Installed {
        name: "library".into(),
        bytes: bytes.to_vec(),
    };
    let lib = mcui::data::Lib::new(installed, status).expect("the model loads the library");
    let rows = 6;
    let fitted = |n: usize| {
        let statement = lib.statement(n);
        let exprs = statement.all();
        let hyps = statement.hyps.len();
        let indent = match hyps {
            0 => 0,
            _ => text_width(&format!("{hyps}.")) + 2,
        };
        let widths: Vec<usize> = (0..=hyps)
            .map(|s| STATEMENT_WIDTH - if s == hyps { 0 } else { indent })
            .collect();
        let items: Vec<Fit> = exprs
            .iter()
            .zip(&widths)
            .map(|(&expr, &width)| Fit { expr, width })
            .collect();
        let mut folds = fit(&items, rows);
        if items.len() > rows {
            let last = items.len() - 1;
            folds[last] = fit_one(items[last].expr, items[last].width, rows);
        }
        (statement, widths, indent, folds)
    };
    let n = (0..decoded(bytes).assertions.len())
        .find(|&n| {
            let (statement, _, _, folds) = fitted(n);
            statement.hyps.len() > 1 && folds.iter().any(|f| f.count() > 0)
        })
        .expect("an assertion with hypotheses that folds");
    let (statement, widths, indent, folds) = fitted(n);
    let hyps = statement.hyps.len();
    let exprs = statement.all();
    let total: usize = (0..=hyps)
        .map(|s| layout(exprs[s], &folds[s], widths[s]).rows())
        .sum();

    let mut app = App::start(built);
    let loaded = app.far(
        "far_fm_assertion",
        In {
            hl: n as u16,
            ..In::default()
        },
    );
    assert_eq!(loaded.status(), 0);
    let fit_call = app.far(
        "far_fm_fit",
        In {
            bc: (rows as u16) << 8,
            de: (((STATEMENT_WIDTH - indent) as u16) << 8) | STATEMENT_WIDTH as u16,
            ..In::default()
        },
    );
    assert_eq!(fit_call.status(), 0);
    assert_eq!(fit_call.page, BASE);
    assert_eq!(usize::from(fit_call.regs.hl), total, "the lines together");

    app.far("far_ui_clear", In::default());
    let mut canvas = Canvas::default();
    let mut row = 1;
    for s in 0..=hyps {
        let selected = app.far(
            "far_fm_select",
            In {
                de: if s == hyps { 0xFF } else { s as u16 },
                ..In::default()
            },
        );
        assert_eq!(selected.status(), 0);
        let x = GUTTER + STATEMENT_WIDTH - widths[s];
        let drawn = app.far(
            "far_fm_draw",
            In {
                hl: row as u16,
                de: ((widths[s] as u16) << 8) | x as u16,
                bc: (1 << 8) | 7,
                ..In::default()
            },
        );
        assert_eq!(drawn.status(), 0);
        let laid = layout(exprs[s], &folds[s], widths[s]);
        canvas.layout(&laid, x, row, 1..7);
        row += laid.rows() as isize;
    }
    same_frame(
        "the fitted statements",
        &app.frame(),
        &pack(&canvas.into_bitmap()),
    );
}

/// fm_fit and then fm_clip asked from the entry page for a conclusion the one-line preview cuts:
/// the lines and the frame are the model's, and the clip is the draw page's own call.
#[test]
fn fm_clip_asked_from_the_entry_page_cuts_the_conclusion_as_the_list_preview_does() {
    let built = with_library();
    let library = built.library.as_ref().unwrap();
    let (n, expr, width) = conclusions(library)
        .enumerate()
        .find_map(|(n, expr)| {
            let width = (10..60).find(|&w| {
                let plain = layout(&expr, &fit_one(&expr, w, 1), w);
                plain.rows() > 1
            })?;
            Some((n, expr, width))
        })
        .expect("a conclusion that one line cuts");
    let want = fitted(&expr, width, 1);
    assert!(want.pieces.contains(&mcui::fold::Piece::Ellipsis));
    let mut app = App::start(built);
    let loaded = app.far(
        "far_fm_assertion",
        In {
            hl: n as u16,
            ..In::default()
        },
    );
    assert_eq!(loaded.status(), 0);
    let widths = ((width as u16) << 8) | width as u16;
    let fit_call = app.far(
        "far_fm_fit",
        In {
            bc: 1 << 8,
            de: widths,
            ..In::default()
        },
    );
    assert_eq!(fit_call.status(), 0);
    let clip = app.far(
        "far_fm_clip",
        In {
            bc: 1 << 8,
            de: (width as u16) << 8,
            ..In::default()
        },
    );
    assert_eq!(clip.status(), 0);
    assert_eq!(clip.page, BASE);
    assert_eq!(usize::from(clip.regs.bc >> 8), want.rows());
    app.far("far_ui_clear", In::default());
    let drawn = app.far(
        "far_fm_draw",
        In {
            hl: 1,
            de: ((width as u16) << 8) | GUTTER as u16,
            bc: (1 << 8) | 7,
            ..In::default()
        },
    );
    assert_eq!(drawn.status(), 0);
    let mut canvas = Canvas::default();
    canvas.layout(&want, GUTTER, 1, 1..7);
    same_frame(
        "the clipped conclusion",
        &app.frame(),
        &pack(&canvas.into_bitmap()),
    );
    let again = app.far(
        "far_fm_clip",
        In {
            bc: 1 << 8,
            de: (width as u16) << 8,
            ..In::default()
        },
    );
    assert_eq!(again.status(), 11, "FM_ERR_CLIPPED");
}
