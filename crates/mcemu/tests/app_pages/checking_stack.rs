//! What the stack of an idle call of the checking screen holds at its deepest instruction, read
//! from the app with nothing written into it: the words between the shell's call of scr_idle and
//! the stack pointer, each classed by what pushed it, and the figures screen_checking.inc's header
//! states against the tables the other tests pin.

use crate::app::*;
use crate::checking_depth::Class;
use crate::checking_frames::*;
use crate::checking_idle::STUB;
use crate::checking_real_cost::ROM_DEPTHS;
use crate::checkrig::{Run, WAIT};
use crate::realos::BASE;
use crate::shellrig::F2;
use crate::timer_spacing::{REFERENCE_STACK, STUB_STACK};

/// The bytes a far call holds below its caller's return address: the saved page and the callee's
/// return address.
const CROSSING: u16 = 4;
const HEADER: &str = include_str!("../../../../app/src/screen_checking.inc");

/// The stack at the deepest instruction of one idle call: the words from the nearest the caller
/// to the stack pointer, scr_idle's return address first.
pub struct Deepest {
    pub words: Vec<u16>,
    /// BC and HL the first time the idle call reached each address watched, which stands on the
    /// page the watch names.
    pub seen: Vec<Option<(u16, u16)>>,
}

impl Deepest {
    pub fn bytes(&self) -> u16 {
        2 * self.words.len() as u16
    }
}

/// Steps the idle call the machine stands at, interrupts off, from the call of scr_idle to its
/// return and says what the stack held where it was lowest; the first instruction that reaches the
/// lowest point is the one reported.
pub fn deepest(run: &mut Run, watch: &[(u8, u16)]) -> Deepest {
    let back = run.shell.app.label("app_work") + 8;
    let mut regs = run.m().regs();
    let sp0 = regs.sp;
    regs.iff1 = 0;
    regs.iff2 = 0;
    run.m().set_regs(&regs);
    let mut best = (0, Vec::new());
    let mut seen = vec![None; watch.len()];
    for _ in 0..3_000_000 {
        run.m().resume(1);
        let r = run.m().regs();
        for (slot, &(page, at)) in seen.iter_mut().zip(watch) {
            if slot.is_none() && r.pc == at && run.m().in_port(6) == page {
                *slot = Some((r.bc, r.hl));
            }
        }
        if r.pc == back && r.sp == sp0 {
            let words: Vec<u16> = best
                .1
                .chunks(2)
                .rev()
                .map(|w: &[u8]| u16::from_le_bytes([w[0], w[1]]))
                .collect();
            assert!(!words.is_empty(), "the call pushed something");
            return Deepest { words, seen };
        }
        let depth = sp0.wrapping_sub(r.sp);
        if depth >= 512 {
            continue;
        }
        if depth > best.0 {
            best = (depth, run.m().read_ram(r.sp, usize::from(depth)));
        }
    }
    panic!("the idle call never returned");
}

/// The address after every `call target` in a page image.
fn calls_to(page: &[u8], target: u16) -> Vec<u16> {
    let [t0, t1] = target.to_le_bytes();
    (0..page.len() - 2)
        .filter(|&i| page[i..i + 3] == [0xCD, t0, t1])
        .map(|i| 0x4000 + i as u16 + 3)
        .collect()
}

struct Pages {
    entry: Vec<u8>,
    kernel: Vec<u8>,
}

fn pages(built: &Built) -> Pages {
    let all = mcemu::decode_app(&built.file).unwrap();
    Pages {
        entry: all[0].to_vec(),
        kernel: all[usize::from(BASE - KERNEL_PAGE)].to_vec(),
    }
}

/// The words every idle call shares at the top of the stack: the return into the shell's work
/// loop, the return into scr_idle and the one word the screen's idle routine pushes, which is HL as
/// it stood when checking_idle reached its `push hl`, `idle_hl`. Returns the words that follow.
fn shell_share<'a>(built: &Built, p: &Pages, words: &'a [u16], idle_hl: u16) -> &'a [u16] {
    let idle = built.label("scr_idle");
    let sites: Vec<u16> = calls_to(&p.entry, built.label("scr_on_top"))
        .into_iter()
        .filter(|s| (idle..idle + 32).contains(s))
        .collect();
    assert_eq!(sites.len(), 1, "one call of scr_on_top in scr_idle");
    assert_eq!(words[0], built.label("app_work") + 8, "back into the shell");
    assert_eq!(words[1], sites[0], "back into scr_idle");
    assert_eq!(words[2], idle_hl, "the HL checking_idle pushes");
    &words[3..]
}

/// A crossing's two words: the saved page, whose high byte is the page the caller stood on, and
/// the return address into far_cross. Returns the words that follow it.
fn crossing<'a>(built: &Built, p: &Pages, words: &'a [u16], from: u8) -> &'a [u16] {
    let sites = calls_to(&p.entry, built.label("far_jump"));
    assert_eq!(sites.len(), 1, "far_jump is called once, by far_cross");
    assert_eq!((words[0] >> 8) as u8, from, "the saved page");
    assert_eq!(words[1], sites[0], "the return into far_cross");
    &words[2..]
}

/// What the idle call is watched at: BC and HL where the job calls the store's set, and HL where
/// checking_idle pushes it.
fn watched(built: &Built) -> [(u8, u16); 2] {
    [
        (KERNEL_PAGE, built.label("ckfar_store_set")),
        (BASE, built.label("ki_work")),
    ]
}

/// What pushed a word below the store's crossing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Word {
    /// store_set's `push bc`, the BC the job called it with.
    BcPush,
    /// store_set's `push hl`, the HL the job called it with.
    HlPush,
    /// The return into store_set from its call of store_data.
    RetStoreSet,
    /// The return from store_data's `rst 28h` and its word for _ChkFindSym, as the stub OS holds it
    /// before skipping the word and as the reference OS holds it after.
    RetBcall,
    /// A register as store_data holds it at that bcall: HL, DE and BC as store_name's copy leaves
    /// them and AF as store_set's range check does.
    RegHl,
    RegDe,
    RegBc,
    RegAf,
    /// An address the OS holds, in its range 0 to 7FFFh.
    Os,
}

/// Classes the words below a store crossing, nearest the caller first, and panics on a word it
/// cannot class. `bc` and `hl` are the registers the job called the store's set with.
fn classify_store(built: &Built, p: &Pages, words: &[u16], bc: u16, hl: u16) -> Vec<Word> {
    let page = &p.entry;
    let at = |a: u16| usize::from(a - 0x4000);
    let [d0, d1] = built.label("store_data").to_le_bytes();
    let [s0, s1] = 0x42F1u16.to_le_bytes();
    let regs = [
        (Word::RegHl, built.label("store_name_text") + 9),
        (Word::RegDe, built.label("OP1") + 9),
        (Word::RegBc, 0),
        (Word::RegAf, built.label("ST_RANGE") << 8 | 0x81),
    ];
    let entry_end = 0x4000 + page.len() as u16;
    words
        .iter()
        .enumerate()
        .map(|(i, &w)| match i {
            0 => {
                assert_eq!(w, bc, "store_set's push bc");
                Word::BcPush
            }
            1 => {
                assert_eq!(w, hl, "store_set's push hl");
                Word::HlPush
            }
            2 => {
                assert!(
                    (0x4003..entry_end).contains(&w),
                    "{w:04X} is not on the entry page"
                );
                assert_eq!(
                    page[at(w - 3)..at(w)],
                    [0xCD, d0, d1],
                    "a call of store_data"
                );
                Word::RetStoreSet
            }
            3 => {
                assert!(
                    (0x4003..entry_end).contains(&w),
                    "{w:04X} is not on the entry page"
                );
                let before_dw = page[at(w - 1)] == 0xEF && page[at(w)..at(w) + 2] == [s0, s1];
                let after_dw = page[at(w - 3)] == 0xEF && page[at(w - 2)..at(w)] == [s0, s1];
                assert!(
                    before_dw || after_dw,
                    "{w:04X} is not a return into a bcall of _ChkFindSym"
                );
                Word::RetBcall
            }
            _ => match regs.iter().find(|r| r.1 == w) {
                Some(r) => r.0,
                None if w < 0x8000 => Word::Os,
                None => panic!("word {i} below the store's crossing, {w:04X}, has no class"),
            },
        })
        .collect()
}

/// The registers at the two watched addresses, which the idle call must have reached.
fn seen(d: &Deepest) -> ((u16, u16), (u16, u16)) {
    (
        d.seen[0].expect("the job called store_set"),
        d.seen[1].expect("checking_idle ran"),
    )
}

fn at_idle_call(run: &mut Run, skip: usize) {
    let work = run.shell.app.label("app_work");
    for _ in 0..skip {
        run.run_to_addr("the call of scr_idle", work + 5, WAIT);
        run.m().resume(1);
    }
    run.run_to_addr("the call of scr_idle", work + 5, WAIT);
}

/// An idle call that steps, on the stub OS: two crossings are open, the screen's to the job and the
/// job's to the store, and between them the job's own push and call.
#[test]
fn the_deepest_instruction_of_a_step_has_two_crossings_open_and_the_words_the_calls_pushed() {
    let built = proofs();
    let p = pages(built);
    let table = empty_table(built);
    let mut run = Run::boot_bare(built, Some(&table));
    run.tap(F2);
    at_idle_call(&mut run, 2);
    assert_eq!(run.byte("CKS_PHASE"), 0, "a call of the steps");
    let d = deepest(&mut run, &watched(built));
    let figure = STUB.iter().find(|c| c.0 == Class::StepStays).unwrap().1;
    assert_eq!(figure.0, figure.1);
    assert_eq!(d.bytes(), figure.0, "the figure the tables pin");
    let (store_set, idle) = seen(&d);
    let w = shell_share(built, &p, &d.words, idle.1);
    let screen_call = calls_to(&p.entry, built.label("far_check_step"));
    assert_eq!(screen_call.len(), 1, "the screen calls far_check_step once");
    assert_eq!(w[0], screen_call[0], "back into the screen");
    let w = crossing(built, &p, &w[1..], BASE);
    assert_eq!(
        w[0], store_set.0,
        "the job's push bc before its call of the store"
    );
    assert_eq!(w[0] >> 8, 1, "B, the mark of an accepted assertion");
    assert_eq!(
        calls_to(&p.kernel, built.label("ckfar_store_set")),
        [w[1]],
        "the job's call of store_set, its only one"
    );
    let w = crossing(built, &p, &w[2..], KERNEL_PAGE);
    use Word::*;
    assert_eq!(
        classify_store(built, &p, w, store_set.0, store_set.1),
        [
            BcPush,
            HlPush,
            RetStoreSet,
            RetBcall,
            RegHl,
            RegDe,
            RegBc,
            RegAf
        ],
        "the store's own words and the stub OS's bcall"
    );
}

/// The CRC step that reaches the kernel: one crossing open and the job's own call of the kernel,
/// which runs on its own stack.
#[test]
fn the_deepest_instruction_of_a_chunk_has_one_crossing_open_and_the_job_calling_the_kernel() {
    let built = padded();
    let p = pages(built);
    let mut run = Run::boot_bare(built, None);
    run.tap(F2);
    at_idle_call(&mut run, 3);
    assert_eq!(run.byte("CKS_PHASE"), 1, "a call of the CRC run");
    assert!(run.byte("ck_chunks") >= 1, "a chunk call, not the start");
    let d = deepest(&mut run, &[(BASE, built.label("ki_work"))]);
    let figure = STUB.iter().find(|c| c.0 == Class::Chunk).unwrap().1;
    assert_eq!(figure.0, figure.1);
    assert_eq!(d.bytes(), figure.0, "the figure the tables pin");
    let idle = d.seen[0].expect("checking_idle ran");
    let w = shell_share(built, &p, &d.words, idle.1);
    let screen_call = calls_to(&p.entry, built.label("far_check_crc_step"));
    assert_eq!(
        screen_call.len(),
        1,
        "the screen calls far_check_crc_step once"
    );
    assert_eq!(w[0], screen_call[0], "back into the screen");
    let w = crossing(built, &p, &w[1..], BASE);
    let kernel = calls_to(&p.kernel, built.label("kernel_crc_chunk"));
    assert_eq!(kernel.len(), 1, "the job calls kernel_crc_chunk once");
    let fast = calls_to(&p.kernel, built.label("ck_fast"));
    assert_eq!(
        w.len(),
        1,
        "one plain call of the job, nothing of the kernel's"
    );
    assert!(
        w[0] == kernel[0] || fast.contains(&w[0]),
        "the job's call of ck_fast or kernel_crc_chunk, which stand at one depth"
    );
}

/// A step at its deepest on the reference OS: the same two crossings, and the store's and the OS's
/// own words below them.
#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_the_deepest_instruction_of_a_step_has_two_crossings_open() {
    let built = shipped_staged();
    let p = pages(built);
    let mut run = crate::checking_real::launched_bare(built);
    run.m().press_key(F2);
    let work = run.shell.app.label("app_work");
    let mut calls = 0;
    loop {
        run.run_to_addr("the call of scr_idle", work + 5, WAIT);
        if calls == 1 {
            run.m().release_key(F2);
        }
        if run.byte("CKS_PHASE") == 0 && run.byte("ck_state") == 3 && calls > 2 {
            break;
        }
        calls += 1;
        run.m().resume(1);
    }
    let d = deepest(&mut run, &watched(built));
    for (i, w) in d.words.iter().enumerate() {
        println!("reference word {i}: {w:04X}");
    }
    let figure = ROM_DEPTHS
        .iter()
        .find(|c| c.0 == Class::StepStays)
        .unwrap()
        .1;
    assert_eq!(figure.0, figure.1);
    assert_eq!(d.bytes(), figure.0, "the figure the tables pin");
    let (store_set, idle) = seen(&d);
    let w = shell_share(built, &p, &d.words, idle.1);
    let screen_call = calls_to(&p.entry, built.label("far_check_step"));
    assert_eq!(w[0], screen_call[0], "back into the screen");
    let w = crossing(built, &p, &w[1..], BASE);
    assert_eq!(
        w[0], store_set.0,
        "the job's push bc before its call of the store"
    );
    assert_eq!(w[0] >> 8, 1, "B, the mark of an accepted assertion");
    assert_eq!(
        calls_to(&p.kernel, built.label("ckfar_store_set")),
        [w[1]],
        "the job's call of store_set, its only one"
    );
    let w = crossing(built, &p, &w[2..], KERNEL_PAGE);
    use Word::*;
    assert_eq!(
        classify_store(built, &p, w, store_set.0, store_set.1),
        [
            BcPush,
            HlPush,
            RetStoreSet,
            RetBcall,
            Os,
            Os,
            RegHl,
            RegAf,
            RegBc,
            RegDe,
            RegHl,
            Os,
            Os,
            Os,
            Os
        ],
        "the store's own words and the reference OS's"
    );
}

/// The numbers that follow `phrase` in the header's stack paragraph, up to the end of its clause.
fn figures_after(phrase: &str) -> Vec<u16> {
    let start = HEADER
        .find("; Stack, from the shell's call")
        .expect("the stack paragraph");
    let end = HEADER[start..]
        .find("; Cost of scr_draw")
        .expect("the paragraph ends")
        + start;
    let text: String = HEADER[start..end]
        .lines()
        .map(|l| l.trim_start_matches(';').trim())
        .collect::<Vec<_>>()
        .join(" ");
    let from = text
        .find(phrase)
        .unwrap_or_else(|| panic!("no {phrase:?} in the header"))
        + phrase.len();
    let clause = text[from..].split([';', '.']).next().unwrap();
    clause
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap())
        .collect()
}

fn stub(class: Class) -> u16 {
    STUB.iter().find(|c| c.0 == class).unwrap().1.1
}

fn reference(class: Class) -> u16 {
    ROM_DEPTHS.iter().find(|c| c.0 == class).unwrap().1.1
}

/// The figures the header gives for each call, stop and interrupt are the ones the tests pin.
#[test]
fn the_stack_figures_in_the_checking_screens_header_are_the_ones_the_tests_pin() {
    use Class::*;
    let calls = [
        StepStays,
        StepRedraws,
        Chunk,
        EndsCrcRun,
        Finishing,
        AfterFinish,
    ];
    assert_eq!(figures_after("stub OS "), calls.map(stub), "by call, stub");
    assert_eq!(
        figures_after("reference OS "),
        calls.map(reference),
        "by call, reference"
    );
    assert_eq!(
        figures_after("ON at the idle point "),
        [stub(StopOn), reference(StopOn)]
    );
    assert_eq!(
        figures_after("CK_PAUSED from the steps "),
        [stub(PausedStep), stub(PausedRead), reference(PausedRead)]
    );
    assert_eq!(figures_after("a reader failure "), [stub(FailedStep)]);
    assert_eq!(figures_after("the damaged notice "), [stub(Damaged)]);
    let (deepest_stub, deepest_ref) = (stub(EndsCrcRun), reference(EndsCrcRun));
    assert_eq!(figures_after("The deepest, "), [deepest_stub, deepest_ref]);
    assert_eq!(
        figures_after("the handler's bytes, "),
        [
            STUB_STACK,
            REFERENCE_STACK,
            deepest_stub + STUB_STACK,
            deepest_ref + REFERENCE_STACK
        ]
    );
    assert_eq!(
        figures_after("A step that stays is "),
        [2 * CROSSING, CROSSING, CROSSING],
        "deeper than with the job on the entry page, then the two crossings"
    );
}
