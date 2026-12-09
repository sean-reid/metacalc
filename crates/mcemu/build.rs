use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::exit;

#[path = "build_support/spasm.rs"]
mod spasm_run;

const ROM_SIZE: usize = 0x20_0000;
const PAGE: usize = 0x4000;
const BOOT_PAGE: usize = 0x7F;

/// Test routines: source, output name, spasm defines.
const ROUTINES: &[(&str, &str, &[&str])] = &[
    ("sum.z80", "sum_ram.bin", &["ENTRY=$9000", "RESULT=$A000"]),
    ("sum.z80", "sum_flash.bin", &["ENTRY=$4000", "RESULT=$A000"]),
    ("lcd_busy.z80", "lcd_busy.bin", &[]),
    ("lcd_busy.z80", "lcd_wait.bin", &["WAIT"]),
    ("keys.z80", "keys.bin", &["RESULT=$A000"]),
    ("count.z80", "count.bin", &["ENTRY=$9000"]),
    ("on_key.z80", "on_key.bin", &["RESULT=$A000"]),
    (
        "idle_script.z80",
        "idle_script.bin",
        &["ENTRY=$B700", "STATE=$B800", "BLITS=$8F00", "KEYS=$8F10"],
    ),
];

/// Routines that call the stub's OS services: source, output name, spasm defines.
const OS_ROUTINES: &[(&str, &str, &[&str])] = &[
    (
        "os_call.z80",
        "os_getcsc.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_GetCSC", "WAIT=2"],
    ),
    (
        "os_call.z80",
        "os_getcsc_once.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_GetCSC", "WAIT=1"],
    ),
    (
        "os_call.z80",
        "os_getcsc_blind.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_GetCSC"],
    ),
    (
        "os_iff.z80",
        "os_iff_getcsc_off.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_GetCSC"],
    ),
    (
        "os_iff.z80",
        "os_iff_getcsc_on.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_GetCSC", "ON"],
    ),
    (
        "os_iff.z80",
        "os_iff_put_c_off.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_PutC"],
    ),
    (
        "os_iff.z80",
        "os_iff_put_c_on.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_PutC", "ON"],
    ),
    (
        "os_iff.z80",
        "os_iff_clr_lcd_full_off.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_ClrLCDFull"],
    ),
    (
        "os_iff.z80",
        "os_iff_gr_buf_cpy_off.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_GrBufCpy"],
    ),
    (
        "os_iff.z80",
        "os_iff_clr_lcd_full_on.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_ClrLCDFull", "ON"],
    ),
    (
        "os_iff.z80",
        "os_iff_gr_buf_cpy_on.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_GrBufCpy", "ON"],
    ),
    (
        "os_clobber.z80",
        "os_clobber_interrupt.bin",
        &["ENTRY=$9000", "RESULT=$A000", "INTERRUPT"],
    ),
    (
        "os_clobber.z80",
        "os_clobber_put_c.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_PutC"],
    ),
    (
        "os_call.z80",
        "os_exit.bin",
        &[
            "ENTRY=$9000",
            "RESULT=$A000",
            "SERVICE=_JForceCmdNoChar",
            "JUMP",
            "IM1",
        ],
    ),
    (
        "os_call.z80",
        "os_bcall_missing.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=$4A4A"],
    ),
    (
        "os_call.z80",
        "os_bjump_missing.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=$4B4B", "JUMP"],
    ),
    (
        "os_lcd.z80",
        "os_gr_buf_cpy.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_GrBufCpy"],
    ),
    (
        "os_lcd.z80",
        "os_clr_lcd_full.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_ClrLCDFull"],
    ),
    (
        "os_lcd.z80",
        "os_gr_buf_cpy_mode4.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_GrBufCpy", "MODE=4"],
    ),
    (
        "os_lcd.z80",
        "os_gr_buf_cpy_mode6.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_GrBufCpy", "MODE=6"],
    ),
    (
        "os_lcd.z80",
        "os_gr_buf_cpy_mode7.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_GrBufCpy", "MODE=7"],
    ),
    (
        "os_lcd.z80",
        "os_clr_lcd_full_mode4.bin",
        &[
            "ENTRY=$9000",
            "RESULT=$A000",
            "SERVICE=_ClrLCDFull",
            "MODE=4",
        ],
    ),
    (
        "os_lcd.z80",
        "os_clr_lcd_full_mode6.bin",
        &[
            "ENTRY=$9000",
            "RESULT=$A000",
            "SERVICE=_ClrLCDFull",
            "MODE=6",
        ],
    ),
    (
        "os_lcd.z80",
        "os_gr_buf_cpy_ints_mode4.bin",
        &[
            "ENTRY=$9000",
            "RESULT=$A000",
            "SERVICE=_GrBufCpy",
            "MODE=4",
            "INTERRUPTS",
        ],
    ),
    (
        "os_lcd.z80",
        "os_gr_buf_cpy_ints_mode5.bin",
        &[
            "ENTRY=$9000",
            "RESULT=$A000",
            "SERVICE=_GrBufCpy",
            "MODE=5",
            "INTERRUPTS",
        ],
    ),
    (
        "os_lcd.z80",
        "os_gr_buf_cpy_ints_mode6.bin",
        &[
            "ENTRY=$9000",
            "RESULT=$A000",
            "SERVICE=_GrBufCpy",
            "MODE=6",
            "INTERRUPTS",
        ],
    ),
    (
        "os_lcd.z80",
        "os_gr_buf_cpy_ints_mode7.bin",
        &[
            "ENTRY=$9000",
            "RESULT=$A000",
            "SERVICE=_GrBufCpy",
            "MODE=7",
            "INTERRUPTS",
        ],
    ),
    (
        "os_lcd.z80",
        "os_clr_lcd_full_ints_mode4.bin",
        &[
            "ENTRY=$9000",
            "RESULT=$A000",
            "SERVICE=_ClrLCDFull",
            "MODE=4",
            "INTERRUPTS",
        ],
    ),
    (
        "os_lcd.z80",
        "os_clr_lcd_full_ints_mode5.bin",
        &[
            "ENTRY=$9000",
            "RESULT=$A000",
            "SERVICE=_ClrLCDFull",
            "MODE=5",
            "INTERRUPTS",
        ],
    ),
    (
        "os_lcd.z80",
        "os_clr_lcd_full_ints_mode6.bin",
        &[
            "ENTRY=$9000",
            "RESULT=$A000",
            "SERVICE=_ClrLCDFull",
            "MODE=6",
            "INTERRUPTS",
        ],
    ),
    (
        "os_lcd.z80",
        "os_clr_lcd_full_ints_mode7.bin",
        &[
            "ENTRY=$9000",
            "RESULT=$A000",
            "SERVICE=_ClrLCDFull",
            "MODE=7",
            "INTERRUPTS",
        ],
    ),
    (
        "os_lcd.z80",
        "os_clr_lcd_full_mode7.bin",
        &[
            "ENTRY=$9000",
            "RESULT=$A000",
            "SERVICE=_ClrLCDFull",
            "MODE=7",
        ],
    ),
    (
        "os_service.z80",
        "os_chk_find_sym.bin",
        &["ENTRY=$9000", "RESULT=$9100", "SERVICE=_ChkFindSym"],
    ),
    (
        "os_service.z80",
        "os_enough_mem.bin",
        &["ENTRY=$9000", "RESULT=$9100", "SERVICE=_EnoughMem"],
    ),
    (
        "os_service.z80",
        "os_create_app_var.bin",
        &["ENTRY=$9000", "RESULT=$9100", "SERVICE=_CreateAppVar"],
    ),
    (
        "os_service.z80",
        "os_del_var_arc.bin",
        &["ENTRY=$9000", "RESULT=$9100", "SERVICE=_DelVarArc"],
    ),
    (
        "os_service.z80",
        "os_arc_unarc.bin",
        &["ENTRY=$9000", "RESULT=$9100", "SERVICE=_Arc_Unarc"],
    ),
    (
        "os_service.z80",
        "os_create_r_list.bin",
        &["ENTRY=$9000", "RESULT=$9100", "SERVICE=_CreateRList"],
    ),
    (
        "os_service.z80",
        "os_load_de_ind_paged.bin",
        &["ENTRY=$9000", "RESULT=$9100", "SERVICE=_LoadDEIndPaged"],
    ),
    (
        "os_clobber.z80",
        "os_clobber_getcsc.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_GetCSC"],
    ),
    (
        "os_clobber.z80",
        "os_clobber_clr_lcd_full.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_ClrLCDFull"],
    ),
    (
        "os_clobber.z80",
        "os_clobber_gr_buf_cpy.bin",
        &["ENTRY=$9000", "RESULT=$A000", "SERVICE=_GrBufCpy"],
    ),
    (
        "os_reliant.z80",
        "os_reliant.bin",
        &["ENTRY=$9000", "RESULT=$A000"],
    ),
    ("os_irq.z80", "os_irq.bin", &["ENTRY=$9000", "RESULT=$A000"]),
    (
        "os_on_irq.z80",
        "os_on_irq_flags.bin",
        &["ENTRY=$9000", "RESULT=$A000", "IYVAL=$89F0"],
    ),
    (
        "os_on_irq.z80",
        "os_on_irq_other.bin",
        &["ENTRY=$9000", "RESULT=$A000", "IYVAL=$BEEF"],
    ),
];

/// Kernel images with the test entry stub: output name and spasm defines. The first is the
/// default layout; each is a layout the checks in assemble_kernel accept.
const IMAGES: &[(&str, &[&str])] = &[
    ("kernel_test", &[]),
    (
        "kernel_test_moved",
        &["KERNEL_RAM_LOW=$C100", "KERNEL_RAM_HIGH=$E000"],
    ),
    (
        "kernel_test_top",
        &["KERNEL_RAM_LOW=$EE00", "KERNEL_RAM_HIGH=$C100"],
    ),
];

fn fail(msg: &str) -> ! {
    eprintln!("error: {msg}");
    exit(1);
}

fn tilem_sources() -> Vec<PathBuf> {
    println!("cargo:rerun-if-env-changed=TILEM_SRC");
    let Some(root) = env::var_os("TILEM_SRC") else {
        fail("TILEM_SRC is not set; run scripts/fetch-tilem.sh and point it at the checkout");
    };
    let emu = Path::new(&root).join("emu");
    if !emu.join("tilem.h").is_file() {
        fail(&format!(
            "TILEM_SRC={} has no emu/tilem.h; run scripts/fetch-tilem.sh",
            Path::new(&root).display()
        ));
    }
    println!("cargo:rerun-if-changed={}", emu.display());
    let mut files = Vec::new();
    let mut dirs = vec![emu.clone()];
    for entry in fs::read_dir(&emu).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() && path.file_name().unwrap().to_string_lossy().starts_with('x') {
            dirs.push(path);
        }
    }
    for dir in dirs {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "c") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn compile_tilem() {
    let files = tilem_sources();
    let emu = Path::new(&env::var_os("TILEM_SRC").unwrap()).join("emu");
    cc::Build::new()
        .files(&files)
        .file("csrc/harness.c")
        .file("csrc/watch.c")
        .include(&emu)
        .include(emu.join("xz"))
        .define("HAVE_STDINT_H", "1")
        .define("HAVE_INTTYPES_H", "1")
        .define("HAVE_STRING_H", "1")
        .define("PACKAGE_VERSION", "\"pinned\"")
        .define("restrict", "__restrict")
        .define("time", "mcemu_time")
        .define("_POSIX_C_SOURCE", "200809L")
        .warnings(false)
        .opt_level(2)
        .compile("tilem");
    println!("cargo:rerun-if-changed=csrc/harness.c");
    println!("cargo:rerun-if-changed=csrc/watch.c");
    println!("cargo:rerun-if-changed=csrc/watch.h");
}

fn spasm_try(src: &Path, out: &Path, defines: &[&str], args: &[&str]) -> Result<(), String> {
    spasm_run::assemble(src, out, defines, args)
}

fn spasm(src: &Path, out: &Path, defines: &[&str], args: &[&str]) {
    println!("cargo:rerun-if-changed={}", src.display());
    if let Err(why) = spasm_try(src, out, defines, args) {
        fail(&format!("spasm failed on {}: {why}", src.display()));
    }
}

fn main() {
    println!("cargo:rerun-if-env-changed=SPASM");
    println!("cargo:rerun-if-changed=../../scripts/spasm.sh");
    println!("cargo:rerun-if-changed=build_support/spasm.rs");
    compile_tilem();

    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let dir = Path::new("stub");
    let os = out.join("os.bin");
    let boot = out.join("boot.bin");
    for part in ["os.z80", "vars.z80", "varsvc.z80"] {
        println!("cargo:rerun-if-changed={}", dir.join(part).display());
    }
    spasm(&dir.join("os.z80"), &os, &[], &["-L", "-I", "stub"]);
    write_stub_labels(&out.join("os.lab"), &out.join("stub_labels.rs"));
    spasm(&dir.join("boot.z80"), &boot, &[], &[]);
    let mut rom = vec![0xFF; ROM_SIZE];
    for (bin, at) in [(os, 0), (boot, BOOT_PAGE * PAGE)] {
        let bytes = fs::read(bin).unwrap();
        rom[at..at + bytes.len()].copy_from_slice(&bytes);
    }
    fs::write(out.join("stub.rom"), rom).unwrap();

    for (src, name, defines) in ROUTINES {
        spasm(
            &Path::new("tests/routines").join(src),
            &out.join(name),
            defines,
            &[],
        );
    }
    let (_, _, idle_defines) = ROUTINES
        .iter()
        .find(|(_, name, _)| *name == "idle_script.bin")
        .expect("the idle routine is built");
    fs::write(out.join("idle_script.defs"), idle_defines.join("\n")).unwrap();
    for (src, name, defines) in OS_ROUTINES {
        spasm(
            &Path::new("tests/routines").join(src),
            &out.join(name),
            defines,
            &["-I", "../../app/src"],
        );
    }
    assemble_kernel(&out);
    assemble_ui(&out);
    assemble_scr(&out);
    assemble_reader(&out);
    assemble_layout_probes(&out);
    assemble_page_ports(&out);
    assemble_far_call(&out);
    assemble_probe_ram_probes(&out);
    spasm(
        &Path::new("tests/routines").join("launch_state.z80"),
        &out.join("launch_state.8xk"),
        &[],
        &["-I", "../../app/src", "-L"],
    );
    for name in ["sparecheck_test", "sparescreen_test", "kerncheck_test"] {
        spasm(
            &Path::new("tests/routines").join(format!("{name}.z80")),
            &out.join(format!("{name}.bin")),
            &[],
            &[
                "-I",
                "../../app/src",
                "-I",
                "../../probe",
                "-I",
                "../../kernel",
                "-L",
            ],
        );
    }
    match spasm_try(
        &Path::new("tests/routines").join("kerncheck_test.z80"),
        &out.join("kerncheck_probe.bin"),
        &["KD_SCRATCH_SIZE=35"],
        &[
            "-I",
            "../../app/src",
            "-I",
            "../../probe",
            "-I",
            "../../kernel",
        ],
    ) {
        Err(why)
            if why.contains(
                "the driver's scratch overlaps, leaves a gap, or runs past KD_SCRATCH_SIZE",
            ) => {}
        other => fail(&format!(
            "a driver scratch too small for its variables gave {other:?}"
        )),
    }
    let font_dir = out.join("ui_font");
    spasm(
        &Path::new("tests/routines").join("kerncheck_test.z80"),
        &out.join("kerncheck_ui.bin"),
        &["WITH_UI"],
        &[
            "-I",
            "../../app/src",
            "-I",
            "../../probe",
            "-I",
            "../../kernel",
            "-I",
            "../../ui",
            "-I",
            "../..",
            "-I",
            font_dir.to_str().unwrap(),
            "-L",
        ],
    );
    spasm(
        Path::new("../../probe/ramprobe.z80"),
        &out.join("ramprobe.bin"),
        &[],
        &["-I", "../../app/src", "-I", "../../probe", "-L"],
    );
    spasm(
        Path::new("../../probe/storecheck.z80"),
        &out.join("storecheck.8xk"),
        &[],
        &["-I", "../../app/src", "-I", "../../probe", "-L"],
    );
    spasm(
        &Path::new("tests/routines").join("check_test.z80"),
        &out.join("check_test.8xk"),
        &[],
        &[
            "-I",
            "../../app/src",
            "-I",
            "../../probe",
            "-I",
            "../../kernel",
            "-I",
            "../..",
            "-L",
        ],
    );
    for f in [
        "../../app/src/check.inc",
        "../../app/src/check_ram.inc",
        "../../app/src/check_step.inc",
        "../../app/src/far_check.inc",
        "../../app/src/far_job.inc",
        "../../app/src/eg_wrappers.inc",
        "../../app/src/far_eg.inc",
        "../../app/src/far_kernel.inc",
        "../../app/src/far_try.inc",
        "../../app/src/page_kernel.inc",
        "../../app/src/page_try.inc",
        "../../app/src/store_marks.inc",
        "../../probe/jobhead.inc",
        "../../probe/jobtail.inc",
        "../../probe/putchar.inc",
    ] {
        println!("cargo:rerun-if-changed={f}");
    }
    for f in [
        "../../probe/storecheck.z80",
        "../../probe/storelists.inc",
        "../../probe/storescript.inc",
        "../../probe/storedraw.inc",
        "../../app/src/store.inc",
        "../../app/src/store_count.inc",
        "../../app/src/store_open.inc",
    ] {
        println!("cargo:rerun-if-changed={f}");
    }
    println!("cargo:rerun-if-changed=../../probe/storeram.inc");
    println!("cargo:rerun-if-changed=../../probe/sparecore.inc");
    println!("cargo:rerun-if-changed=../../probe/sparescreen.inc");
    println!("cargo:rerun-if-changed=../../probe/printnum.inc");
    println!("cargo:rerun-if-changed=../../probe/kerndriver.inc");
    println!("cargo:rerun-if-changed=../../probe/onbreak.inc");
    println!("cargo:rerun-if-changed=../../app/src/libpage.inc");
    println!("cargo:rerun-if-changed=../../app/src/equates.inc");
    println!("cargo:rerun-if-changed=../../app/src/header.inc");
    assemble_key_apps(&out);
}

/// The stub addresses the library needs, as constants named after their labels.
fn write_stub_labels(labels: &Path, out: &Path) {
    const WANTED: &[&str] = &[
        "APP_EXIT",
        "APP_RETURN",
        "FAULT_BCALL",
        "FAULT_BJUMP",
        "FAULT_ERROR",
        "FAULT_LCD",
        "OS_INIT",
        "HOST_INIT",
        "HOST_FIND",
        "HOST_CREATE",
        "HOST_ARCHIVE",
        "HOST_DELETE",
        "HOST_GROW",
        "VS_HEAP_END",
        "VS_VAT_LOW",
        "VS_RESERVE",
        "VS_ARC_NEXT",
        "VS_OG_DONE",
        "VS_CG_DONE",
        "VS_T2",
        "VS_T3",
        "ARC_PAGE",
    ];
    let text = fs::read_to_string(labels).unwrap();
    let mut code = String::new();
    for name in WANTED {
        let value = text
            .lines()
            .find_map(|l| l.split_once(" = $").filter(|(k, _)| k == name))
            .unwrap_or_else(|| fail(&format!("the stub has no label {name}")))
            .1;
        code.push_str(&format!("pub const {name}: u16 = 0x{value};\n"));
    }
    fs::write(out, code).unwrap();
}

/// The kernel on its own, and with the test entry points and a label file for the tests.
fn assemble_kernel(out: &Path) {
    let dir = Path::new("../../kernel");
    for entry in fs::read_dir(dir).unwrap().flatten() {
        println!("cargo:rerun-if-changed={}", entry.path().display());
    }
    let include = dir.to_str().unwrap();
    spasm(
        &dir.join("kernel.z80"),
        &out.join("kernel_standalone.bin"),
        &[],
        &["-I", include, "-I", "../../app/src"],
    );
    println!("cargo:rerun-if-changed=../../app/src/farcall.inc");
    spasm(
        Path::new("tests/routines/kernel_placed.z80"),
        &out.join("kernel_placed.bin"),
        &[],
        &["-I", include, "-I", "../../app/src"],
    );
    let app = Path::new("../../app/src");
    for entry in fs::read_dir(app).unwrap().flatten() {
        println!("cargo:rerun-if-changed={}", entry.path().display());
    }
    println!("cargo:rerun-if-changed=tests/routines/job_placed.z80");
    spasm(
        Path::new("tests/routines/job_placed.z80"),
        &out.join("job_placed.bin"),
        &[],
        &[
            "-I",
            include,
            "-I",
            "../../app/src",
            "-I",
            "../..",
            "-I",
            "../../ui",
        ],
    );
    println!("cargo:rerun-if-changed=tests/routines/eg_placed.z80");
    for entry in fs::read_dir("../../eg").unwrap().flatten() {
        println!("cargo:rerun-if-changed={}", entry.path().display());
    }
    spasm(
        Path::new("tests/routines/eg_placed.z80"),
        &out.join("eg_placed.bin"),
        &[],
        &[
            "-I",
            include,
            "-I",
            "../../app/src",
            "-I",
            "../..",
            "-I",
            "../../ui",
        ],
    );
    let assemble = |defines: &[&str]| {
        spasm_try(
            &dir.join("kernel.z80"),
            &out.join("kernel_base_probe.bin"),
            defines,
            &["-I", include, "-I", "../../app/src"],
        )
    };
    let overlap = "KERNEL_RAM_LOW and KERNEL_RAM_HIGH overlap";
    for (defines, refusal) in [
        (&["KERNEL_RAM_LOW=$C000", "KERNEL_RAM_HIGH=$E000"][..], None),
        (&["KERNEL_RAM_LOW=$EE00", "KERNEL_RAM_HIGH=$C000"][..], None),
        (&["KERNEL_RAM_LOW=$C000", "KERNEL_RAM_HIGH=$D200"][..], None),
        (
            &["KERNEL_RAM_LOW=$C000", "KERNEL_RAM_HIGH=$D100"][..],
            Some(overlap),
        ),
        (&["KERNEL_RAM_LOW=$D000"][..], Some(overlap)),
        (
            &["KERNEL_RAM_LOW=$BF00"][..],
            Some("KERNEL_RAM_LOW runs past bank C"),
        ),
        (
            &["KERNEL_RAM_LOW=$C080"][..],
            Some("KERNEL_RAM_LOW must be a multiple of $100"),
        ),
        (
            &["KERNEL_RAM_LOW=$EF00"][..],
            Some("KERNEL_RAM_LOW runs past bank C"),
        ),
        (
            &["KERNEL_RAM_HIGH=$BF00"][..],
            Some("KERNEL_RAM_HIGH runs past bank C"),
        ),
        (
            &["KERNEL_RAM_HIGH=$E100"][..],
            Some("KERNEL_RAM_HIGH runs past bank C"),
        ),
        (
            &["KERNEL_RAM_HIGH=$D880"][..],
            Some("KERNEL_RAM_HIGH must be a multiple of $100"),
        ),
        (&["KERNEL_RAM_PAGE=7"][..], None),
        (&["KERNEL_RAM_PAGE=2"][..], None),
        (
            &["KERNEL_RAM_PAGE=8"][..],
            Some("there are no pages above 7"),
        ),
        (
            &["KERNEL_RAM_PAGE=0"][..],
            Some("pages 0 and 1 belong to TI-OS"),
        ),
        (
            &["KERNEL_RAM_PAGE=1"][..],
            Some("pages 0 and 1 belong to TI-OS"),
        ),
        (&["KERNEL_RAM_LOW=$EE00", "KERNEL_RAM_HIGH=$C100"][..], None),
        (
            &["KERNEL_RAM_LOW=$EE00", "KERNEL_RAM_HIGH=$E000"][..],
            Some(overlap),
        ),
        (
            &["WORK_LIMIT=130815"][..],
            Some("WORK_LIMIT must be at least"),
        ),
        (&["WORK_LIMIT=1"][..], Some("WORK_LIMIT must be at least")),
        (&["WORK_LIMIT=130816"][..], None),
        (&["WORK_LIMIT=16777215"][..], None),
        (&["WORK_LIMIT=16777216"][..], Some("WORK_LIMIT must fit")),
        (&["CACHE_IDS=$2100"][..], None),
        (
            &["CACHE_IDS=$2080"][..],
            Some("CACHE_IDS must be a multiple of $100"),
        ),
        (
            &["CACHE_IDS=$1FFF"][..],
            Some("CACHE_IDS must be a multiple of $100"),
        ),
    ] {
        match (assemble(defines), refusal) {
            (Ok(()), None) => {}
            (Err(why), Some(want)) if why.contains(want) => {}
            (got, _) => fail(&format!(
                "assembling the kernel with {defines:?} gave {got:?}, wanted {}",
                refusal.map_or("success", |want| want)
            )),
        }
    }
    for (name, defines) in IMAGES {
        spasm(
            Path::new("tests/routines/kernel_test.z80"),
            &out.join(format!("{name}.bin")),
            defines,
            &["-I", include, "-I", "../../app/src", "-L"],
        );
    }
}

/// The canvas with the built-in font, and with its RAM block moved; each with the label file the
/// tests read.
fn assemble_ui(out: &Path) {
    let dir = Path::new("../../ui");
    for entry in fs::read_dir(dir).unwrap().flatten() {
        println!("cargo:rerun-if-changed={}", entry.path().display());
    }
    println!("cargo:rerun-if-changed=../../app/src/ram_map.inc");
    let font_dir = out.join("ui_font");
    fs::create_dir_all(&font_dir).unwrap();
    fs::write(font_dir.join("font.inc"), mcglyph::z80::fonts_include()).unwrap();
    let include = dir.to_str().unwrap();
    let assemble = |source: &Path, defines: &[&str], output: &Path| {
        spasm_try(
            source,
            output,
            defines,
            &[
                "-I",
                include,
                "-I",
                font_dir.to_str().unwrap(),
                "-I",
                "../../app/src",
                "-I",
                "../..",
                "-L",
            ],
        )
    };
    println!("cargo:rerun-if-changed=tests/routines/ui_ref.z80");
    let reference = Path::new("tests/routines/ui_ref.z80");
    for (name, source, defines) in [
        ("ui_test", dir.join("ui.z80"), &[][..]),
        (
            "ui_moved",
            dir.join("ui.z80"),
            &["UI_FRAME=$A000", "UI_VARS=$A500"][..],
        ),
        ("ui_ref", reference.to_path_buf(), &[][..]),
    ] {
        if let Err(why) = assemble(&source, defines, &out.join(format!("{name}.bin"))) {
            fail(&format!("spasm failed on the canvas image {name}: {why}"));
        }
    }
    for (defines, want) in [
        (
            &["UI_VARS=$9326", "FM_SCRATCH=$A000", "APP_BUF=$8806"][..],
            None,
        ),
        (&["UI_VARS=$9640", "FM_SCRATCH=$A000"][..], None),
        (&["UI_FRAME=$93EE", "SCR_STACK=$9000"][..], None),
        (
            &["UI_FRAME=$93EF", "SCR_STACK=$9000"][..],
            Some("HOME_STATE and UI_FRAME overlap"),
        ),
        (&["APP_BUF=$8000"][..], None),
        (&["APP_BUF=$7FFF"][..], Some("APP_BUF runs past bank B")),
        (&["APP_BUF=$BF00"][..], None),
        (&["APP_BUF=$BF01"][..], Some("APP_BUF runs past bank B")),
        (&["APP_BUF=$85EC"][..], None),
        (&["APP_BUF=$85ED"][..], Some("APP_BUF and UI_VARS overlap")),
        (&["APP_BUF=$8806"][..], None),
        (
            &["APP_BUF=$8805"][..],
            Some("APP_BUF and FM_SCRATCH overlap"),
        ),
        (&["APP_BUF=$9240"][..], None),
        (&["APP_BUF=$9241"][..], Some("APP_BUF and UI_FRAME overlap")),
        (
            &[
                "APP_BUF=$9640",
                "SCR_STACK=$A000",
                "HOME_STATE=$A100",
                "HOME_PENDING=$A180",
            ][..],
            None,
        ),
        (
            &["APP_BUF=$963F", "SCR_STACK=$A000"][..],
            Some("APP_BUF and UI_FRAME overlap"),
        ),
        (&["SCR_VARS=$A000", "APP_BUF=$9F00"][..], None),
        (
            &["SCR_VARS=$A000", "APP_BUF=$9F01"][..],
            Some("APP_BUF and SCR_VARS overlap"),
        ),
        (&["SCR_VARS=$A000", "APP_BUF=$A06C"][..], None),
        (
            &["SCR_VARS=$A000", "APP_BUF=$A06B"][..],
            Some("APP_BUF and SCR_VARS overlap"),
        ),
        (&["SCR_STACK=$A000", "APP_BUF=$9F00"][..], None),
        (
            &["SCR_STACK=$A000", "APP_BUF=$9F01"][..],
            Some("APP_BUF and SCR_STACK overlap"),
        ),
        (&["SCR_STACK=$A000", "APP_BUF=$A080"][..], None),
        (
            &["SCR_STACK=$A000", "APP_BUF=$A07F"][..],
            Some("APP_BUF and SCR_STACK overlap"),
        ),
        (&["APP_BUF=$9772"][..], None),
        (
            &["APP_BUF=$9773"][..],
            Some("APP_BUF and KD_SCRATCH overlap"),
        ),
        (&["KD_SCRATCH=$A000", "APP_BUF=$9796"][..], None),
        (
            &["KD_SCRATCH=$A000", "APP_BUF=$9797"][..],
            Some("APP_BUF and FAR_VARS overlap"),
        ),
        (
            &["LIB_STATE=$A400", "KD_SCRATCH=$A000", "APP_BUF=$989C"][..],
            None,
        ),
        (
            &["LIB_STATE=$A400", "KD_SCRATCH=$A000", "APP_BUF=$989B"][..],
            Some("APP_BUF and FAR_VARS overlap"),
        ),
        (
            &["KD_SCRATCH=$A000", "FAR_VARS=$A400", "APP_BUF=$979C"][..],
            None,
        ),
        (
            &["KD_SCRATCH=$A000", "FAR_VARS=$A400", "APP_BUF=$979D"][..],
            Some("APP_BUF and LIB_STATE overlap"),
        ),
        (&["APP_BUF=$9B71"][..], None),
        (
            &["APP_BUF=$9B70"][..],
            Some("APP_BUF and LIB_STATE overlap"),
        ),
        (&["UI_FRAME=$9B71"][..], None),
        (&["KD_SCRATCH=$9640"][..], None),
        (&["LIB_STATE=$9896", "FAR_VARS=$9C00"][..], None),
        (&["LIB_STATE=$989C"][..], None),
        (
            &["LIB_STATE=$989B"][..],
            Some("FAR_VARS and LIB_STATE overlap"),
        ),
        (&["KERNEL_RAM_HIGH=$D700"][..], None),
        (&["SCR_VARS=$9100"][..], None),
        (&["SCR_STACK=$9700"][..], None),
        (
            &[
                "SCR_VARS_SIZE=$80",
                "SCR_STACK_SIZE=$100",
                "HOME_STATE=$A100",
                "HOME_PENDING=$A200",
            ][..],
            None,
        ),
        (&["SCR_VARS=$8000"][..], None),
        (&["SCR_VARS=$7FFF"][..], Some("SCR_VARS runs past bank B")),
        (&["SCR_VARS=$BF94"][..], None),
        (&["SCR_VARS=$BF95"][..], Some("SCR_VARS runs past bank B")),
        (&["SCR_VARS=$8680"][..], None),
        (
            &["SCR_VARS=$8681"][..],
            Some("SCR_VARS and UI_VARS overlap"),
        ),
        (&["SCR_VARS=$8706", "FM_SCRATCH=$A000"][..], None),
        (
            &["SCR_VARS=$8705", "FM_SCRATCH=$A000"][..],
            Some("SCR_VARS and UI_VARS overlap"),
        ),
        (&["SCR_VARS=$92D4"][..], None),
        (
            &["SCR_VARS=$92D5"][..],
            Some("SCR_VARS and UI_FRAME overlap"),
        ),
        (&["SCR_VARS=$9640", "SCR_STACK=$A000"][..], None),
        (
            &["SCR_VARS=$963F", "SCR_STACK=$A000"][..],
            Some("SCR_VARS and UI_FRAME overlap"),
        ),
        (&["SCR_VARS=$9806"][..], None),
        (
            &["SCR_VARS=$9807"][..],
            Some("SCR_VARS and KD_SCRATCH overlap"),
        ),
        (
            &["SCR_VARS=$9896", "FAR_VARS=$A000", "LIB_STATE=$A400"][..],
            None,
        ),
        (
            &["SCR_VARS=$9895", "FAR_VARS=$A000", "LIB_STATE=$A400"][..],
            Some("SCR_VARS and KD_SCRATCH overlap"),
        ),
        (&["SCR_VARS=$982A", "KD_SCRATCH=$A000"][..], None),
        (
            &["SCR_VARS=$982B", "KD_SCRATCH=$A000"][..],
            Some("SCR_VARS and FAR_VARS overlap"),
        ),
        (&["SCR_VARS=$989C", "LIB_STATE=$A000"][..], None),
        (
            &["SCR_VARS=$989B", "LIB_STATE=$A000"][..],
            Some("SCR_VARS and FAR_VARS overlap"),
        ),
        (
            &["SCR_VARS=$9830", "KD_SCRATCH=$A000", "FAR_VARS=$A400"][..],
            None,
        ),
        (
            &["SCR_VARS=$9831", "KD_SCRATCH=$A000", "FAR_VARS=$A400"][..],
            Some("SCR_VARS and LIB_STATE overlap"),
        ),
        (&["SCR_VARS=$9B71"][..], None),
        (
            &["SCR_VARS=$9B70"][..],
            Some("SCR_VARS and LIB_STATE overlap"),
        ),
        (&["SCR_STACK=$8000"][..], None),
        (&["SCR_STACK=$7FFF"][..], Some("SCR_STACK runs past bank B")),
        (&["SCR_STACK=$BF80"][..], None),
        (&["SCR_STACK=$BF81"][..], Some("SCR_STACK runs past bank B")),
        (&["SCR_STACK=$866C"][..], None),
        (
            &["SCR_STACK=$866D"][..],
            Some("SCR_STACK and UI_VARS overlap"),
        ),
        (&["SCR_STACK=$8706", "FM_SCRATCH=$A000"][..], None),
        (
            &["SCR_STACK=$8705", "FM_SCRATCH=$A000"][..],
            Some("SCR_STACK and UI_VARS overlap"),
        ),
        (&["SCR_STACK=$92C0"][..], None),
        (
            &["SCR_STACK=$92C1"][..],
            Some("SCR_STACK and UI_FRAME overlap"),
        ),
        (&["SCR_STACK=$9640"][..], None),
        (
            &["SCR_STACK=$963F"][..],
            Some("SCR_STACK and UI_FRAME overlap"),
        ),
        (&["SCR_STACK=$97F2"][..], None),
        (
            &["SCR_STACK=$97F3"][..],
            Some("SCR_STACK and KD_SCRATCH overlap"),
        ),
        (
            &["SCR_STACK=$9896", "FAR_VARS=$A000", "LIB_STATE=$A400"][..],
            None,
        ),
        (
            &["SCR_STACK=$9895", "FAR_VARS=$A000", "LIB_STATE=$A400"][..],
            Some("SCR_STACK and KD_SCRATCH overlap"),
        ),
        (&["SCR_STACK=$9816", "KD_SCRATCH=$A000"][..], None),
        (
            &["SCR_STACK=$9817", "KD_SCRATCH=$A000"][..],
            Some("SCR_STACK and FAR_VARS overlap"),
        ),
        (&["SCR_STACK=$989C", "LIB_STATE=$A000"][..], None),
        (
            &["SCR_STACK=$989B", "LIB_STATE=$A000"][..],
            Some("SCR_STACK and FAR_VARS overlap"),
        ),
        (
            &["SCR_STACK=$981C", "KD_SCRATCH=$A000", "FAR_VARS=$A400"][..],
            None,
        ),
        (
            &["SCR_STACK=$981D", "KD_SCRATCH=$A000", "FAR_VARS=$A400"][..],
            Some("SCR_STACK and LIB_STATE overlap"),
        ),
        (&["SCR_STACK=$9B71"][..], None),
        (
            &["SCR_STACK=$9B70"][..],
            Some("SCR_STACK and LIB_STATE overlap"),
        ),
        (&["SCR_VARS=$9602", "UI_FRAME=$A000"][..], None),
        (
            &["SCR_VARS=$9603", "UI_FRAME=$A000"][..],
            Some("SCR_VARS and SCR_STACK overlap"),
        ),
        (&["SCR_STACK=$913F"][..], None),
        (
            &["SCR_STACK=$913E"][..],
            Some("SCR_VARS and SCR_STACK overlap"),
        ),
        (&["FM_SCRATCH=$913F", "EG_FIXED=$8706"][..], None),
        (&["FM_SCRATCH=$8FD3", "EG_FIXED=$8706"][..], None),
        (
            &["FM_SCRATCH=$8FD4"][..],
            Some("FM_SCRATCH and SCR_VARS overlap"),
        ),
        (
            &["FM_SCRATCH=$913E"][..],
            Some("FM_SCRATCH and SCR_VARS overlap"),
        ),
        (
            &["FM_SCRATCH=$956E", "UI_FRAME=$A000", "EG_FIXED=$8706"][..],
            None,
        ),
        (
            &["FM_SCRATCH=$956F", "UI_FRAME=$A000"][..],
            Some("FM_SCRATCH and SCR_STACK overlap"),
        ),
        (
            &["FM_SCRATCH=$96EE"][..],
            Some("HOME_STATE and FM_SCRATCH overlap"),
        ),
        (&["FM_SCRATCH=$96F8", "EG_FIXED=$8706"][..], None),
        (
            &["FM_SCRATCH=$96F7"][..],
            Some("HOME_PENDING and FM_SCRATCH overlap"),
        ),
        (
            &["FM_SCRATCH=$96F4"][..],
            Some("HOME_PENDING and FM_SCRATCH overlap"),
        ),
        (
            &["APP_BUF=$96F7"][..],
            Some("HOME_PENDING and APP_BUF overlap"),
        ),
        (
            &["APP_BUF=$96F4"][..],
            Some("HOME_PENDING and APP_BUF overlap"),
        ),
        (&["APP_BUF=$96F8"][..], None),
        (
            &["SCR_STACK=$9670"][..],
            Some("HOME_STATE and SCR_STACK overlap"),
        ),
        (
            &["SCR_VARS=$96EF"][..],
            Some("HOME_STATE and SCR_VARS overlap"),
        ),
        (
            &["SCR_VARS=$96F7"][..],
            Some("HOME_PENDING and SCR_VARS overlap"),
        ),
        (&["SCR_VARS=$96F8"][..], None),
        (&["HOME_STATE=$BFFE"][..], None),
        (
            &["HOME_STATE=$BFFF"][..],
            Some("HOME_STATE runs past bank B"),
        ),
        (&["HOME_PENDING=$BFFC"][..], None),
        (
            &["HOME_PENDING=$BFFD"][..],
            Some("HOME_PENDING runs past bank B"),
        ),
        (&["HOME_STATE=$96F2"][..], None),
        (
            &["HOME_STATE=$96F3"][..],
            Some("HOME_STATE and HOME_PENDING overlap"),
        ),
        (
            &["FM_SCRATCH=$96ED"][..],
            Some("FM_SCRATCH and SCR_STACK overlap"),
        ),
        (&["UI_VARS=$9340"][..], Some("UI_FRAME and UI_VARS overlap")),
        (
            &["UI_VARS=$9880"][..],
            Some("UI_VARS and KD_SCRATCH overlap"),
        ),
        (
            &["UI_VARS=$9B60"][..],
            Some("UI_VARS and LIB_STATE overlap"),
        ),
        (
            &["UI_FRAME=$9860"][..],
            Some("UI_FRAME and KD_SCRATCH overlap"),
        ),
        (
            &["UI_FRAME=$9B00"][..],
            Some("UI_FRAME and LIB_STATE overlap"),
        ),
        (
            &["UI_FRAME=$9B70"][..],
            Some("UI_FRAME and LIB_STATE overlap"),
        ),
        (
            &["LIB_STATE=$9890"][..],
            Some("KD_SCRATCH and LIB_STATE overlap"),
        ),
        (&["UI_VARS=$BFF0"][..], Some("UI_VARS runs past bank B")),
        (&["UI_VARS=$7FF0"][..], Some("UI_VARS runs past bank B")),
        (
            &["KERNEL_RAM_HIGH=$C000"][..],
            Some("KERNEL_RAM_LOW and KERNEL_RAM_HIGH overlap"),
        ),
        (
            &["KERNEL_RAM_LOW=$F000"][..],
            Some("KERNEL_RAM_LOW runs past bank C"),
        ),
        (&["UI_FRAME=$BF00"][..], Some("UI_FRAME runs past bank B")),
        (&["UI_FRAME=$7F00"][..], Some("UI_FRAME runs past bank B")),
        (
            &["KD_SCRATCH=$BFF0"][..],
            Some("KD_SCRATCH runs past bank B"),
        ),
        (
            &["KD_SCRATCH=$7FF0"][..],
            Some("KD_SCRATCH runs past bank B"),
        ),
        (&["LIB_STATE=$BF00"][..], Some("LIB_STATE runs past bank B")),
        (&["LIB_STATE=$7F00"][..], Some("LIB_STATE runs past bank B")),
        (
            &["UI_FRAME_SIZE=$2FF"][..],
            Some("UI_FRAME_SIZE in ram_map.inc must be UI_STRIDE*UI_HEIGHT"),
        ),
        (&["FM_LOW=$C700", "FM_LOW_SIZE=$1000"][..], None),
        (&["FM_LOW_SIZE=$1000"][..], None),
        (
            &["FM_LOW=$C500"][..],
            Some("FM_LOW must not start below KERNEL_RAM_LOW + $100"),
        ),
        (
            &["FM_LOW=$C700"][..],
            Some("FM_LOW runs outside the kernel's low region"),
        ),
        (
            &["FM_LOW_SIZE=$1101"][..],
            Some("FM_LOW runs outside the kernel's low region"),
        ),
        (&["FM_SCRATCH=$8000"][..], None),
        (&["FM_SCRATCH=$9240", "EG_FIXED=$8706"][..], None),
        (&["FM_SCRATCH=$BF00"][..], None),
        (&["FM_RAM_SIZE=$1F00"][..], None),
        (&["FM_RAM=$E000"][..], None),
        (
            &["FM_SCRATCH=$86F0"][..],
            Some("FM_SCRATCH and UI_VARS overlap"),
        ),
        (
            &["FM_SCRATCH=$9300"][..],
            Some("FM_SCRATCH and UI_FRAME overlap"),
        ),
        (
            &["FM_SCRATCH=$9800"][..],
            Some("FM_SCRATCH and KD_SCRATCH overlap"),
        ),
        (
            &["FM_SCRATCH=$9900"][..],
            Some("FM_SCRATCH and LIB_STATE overlap"),
        ),
        (
            &["FM_SCRATCH=$BF80"][..],
            Some("FM_SCRATCH runs past bank B"),
        ),
        (
            &["FM_SCRATCH=$7F80"][..],
            Some("FM_SCRATCH runs past bank B"),
        ),
        (
            &["FM_RAM_SIZE=$2000"][..],
            Some("FM_RAM and LIB_BOUNCE overlap"),
        ),
        (&["FM_RAM=$FE00"][..], Some("FM_RAM and LIB_BOUNCE overlap")),
        (
            &["FM_RAM=$DE00"][..],
            Some("FM_RAM runs outside the kernel's high region"),
        ),
        (
            &["FM_RAM=$EA00"][..],
            Some("FM_RAM runs outside the kernel's high region"),
        ),
        (&["APP_SENTINEL=$8000"][..], None),
        (&["APP_SENTINEL=$BFFF"][..], None),
        (&["APP_SENTINEL=$86EB"][..], None),
        (
            &["APP_SENTINEL=$8906"][..],
            Some("APP_STAGE and APP_SENTINEL overlap"),
        ),
        (&["APP_SENTINEL=$8986"][..], None),
        (
            &["APP_SENTINEL=$8985"][..],
            Some("APP_STAGE and APP_SENTINEL overlap"),
        ),
        (&["APP_STAGE=$8000"][..], None),
        (&["APP_STAGE=$7FFF"][..], Some("APP_STAGE runs past bank B")),
        (&["APP_STAGE=$BF80"][..], None),
        (&["APP_STAGE=$BF81"][..], Some("APP_STAGE runs past bank B")),
        (
            &["APP_STAGE=$8806"][..],
            Some("APP_STAGE and APP_BUF overlap"),
        ),
        (
            &["APP_STAGE=$8706"][..],
            Some("APP_STAGE and FM_SCRATCH overlap"),
        ),
        (
            &["APP_STAGE=$86EC"][..],
            Some("APP_STAGE and UI_VARS overlap"),
        ),
        (
            &["APP_STAGE=$9340"][..],
            Some("APP_STAGE and UI_FRAME overlap"),
        ),
        (
            &["APP_STAGE=$96EE"][..],
            Some("APP_STAGE and HOME_STATE overlap"),
        ),
        (
            &["APP_STAGE=$96F4"][..],
            Some("APP_STAGE and HOME_PENDING overlap"),
        ),
        (
            &["HOME_STATE=$8906"][..],
            Some("APP_STAGE and HOME_STATE overlap"),
        ),
        (&["HOME_STATE=$8986"][..], None),
        (
            &["HOME_PENDING=$8985"][..],
            Some("APP_STAGE and HOME_PENDING overlap"),
        ),
        (&["HOME_PENDING=$8986"][..], None),
        (
            &["APP_SENTINEL=$7FFF"][..],
            Some("APP_SENTINEL runs past bank B"),
        ),
        (
            &["APP_SENTINEL=$C000"][..],
            Some("APP_SENTINEL runs past bank B"),
        ),
        (
            &["APP_SENTINEL=$86EC"][..],
            Some("APP_SENTINEL and UI_VARS overlap"),
        ),
        (
            &["APP_SENTINEL=$8706"][..],
            Some("APP_SENTINEL and FM_SCRATCH overlap"),
        ),
        (
            &["APP_SENTINEL=$8806"][..],
            Some("APP_SENTINEL and APP_BUF overlap"),
        ),
        (
            &["APP_SENTINEL=$9340"][..],
            Some("APP_SENTINEL and UI_FRAME overlap"),
        ),
        (
            &["APP_SENTINEL=$90D3"][..],
            Some("APP_SENTINEL and SCR_VARS overlap"),
        ),
        (
            &["APP_SENTINEL=$966E"][..],
            Some("APP_SENTINEL and SCR_STACK overlap"),
        ),
        (
            &["APP_SENTINEL=$9872"][..],
            Some("APP_SENTINEL and KD_SCRATCH overlap"),
        ),
        (
            &["APP_SENTINEL=$9896"][..],
            Some("APP_SENTINEL and FAR_VARS overlap"),
        ),
        (
            &["APP_SENTINEL=$989B"][..],
            Some("APP_SENTINEL and FAR_VARS overlap"),
        ),
        (
            &["APP_SENTINEL=$989C"][..],
            Some("APP_SENTINEL and LIB_STATE overlap"),
        ),
        (&["UI_VARS_SIZE=$30", "APP_STAGE=$8930"][..], None),
        (
            &["UI_VARS_SIZE=$19"][..],
            Some("the UI variables overlap, leave a gap, or run past UI_VARS_SIZE"),
        ),
    ] {
        match (
            assemble(&dir.join("ui.z80"), defines, &out.join("ui_probe.bin")),
            want,
        ) {
            (Ok(()), None) => {}
            (Err(why), Some(want)) if why.contains(want) => {}
            (got, _) => fail(&format!(
                "the RAM map with {defines:?} gave {got:?}, wanted {}",
                want.unwrap_or("success")
            )),
        }
    }
    const BOX_ERROR: &str =
        "a soft key box must span one or two whole bytes between its edge bytes";
    match assemble(
        &dir.join("ui.z80"),
        &["UI_WIDTH=250"],
        &out.join("ui_probe.bin"),
    ) {
        Err(why) if why.contains(BOX_ERROR) => {}
        other => fail(&format!(
            "soft key boxes too wide for the flip gave {other:?}, not a box error"
        )),
    }
}

/// The screen framework with its fake kinds, as shipped and with its RAM moved, and the layout
/// checks: the variables must fit SCR_VARS_SIZE to the byte and the stack must hold its frames.
fn assemble_scr(out: &Path) {
    println!("cargo:rerun-if-changed=../../scr");
    for entry in fs::read_dir("../../scr").unwrap().flatten() {
        println!("cargo:rerun-if-changed={}", entry.path().display());
    }
    println!("cargo:rerun-if-changed=tests/routines/scr_test.z80");
    println!("cargo:rerun-if-changed=../../app/src/ram_map.inc");
    let src = Path::new("tests/routines/scr_test.z80");
    let args = ["-I", "../../app/src", "-I", "../..", "-L"];
    for (name, defines) in [
        ("scr_test", &[][..]),
        ("scr_moved", &["SCR_VARS=$B000", "SCR_STACK=$B100"][..]),
    ] {
        spasm(src, &out.join(format!("{name}.bin")), defines, &args);
    }
    let probe = out.join("scr_probe.bin");
    for (defines, want) in [
        (&["SCR_VARS_SIZE=42"][..], None),
        (
            &["SCR_VARS_SIZE=41"][..],
            Some("the screen variables overlap, leave a gap, or run past SCR_VARS_SIZE"),
        ),
        (&["SCR_STACK_SIZE=128"][..], None),
        (
            &["SCR_STACK_SIZE=127"][..],
            Some("SCR_STACK_SIZE in ram_map.inc must hold SCR_MAX_DEPTH frames"),
        ),
    ] {
        expect(src, &probe, defines, &args[..4], want);
    }
}

/// The library reader with the test driver: as shipped, with the kernel beside it, with its
/// state and bounce buffer moved, and with a bounce buffer that runs past the end of the kernel's
/// region. Out-of-place addresses must not assemble, each with its own error.
fn assemble_reader(out: &Path) {
    let dir = Path::new("../../lib");
    for entry in fs::read_dir(dir).unwrap().flatten() {
        println!("cargo:rerun-if-changed={}", entry.path().display());
    }
    for entry in fs::read_dir("../../pw").unwrap().flatten() {
        println!("cargo:rerun-if-changed={}", entry.path().display());
    }
    for entry in fs::read_dir("../../eg").unwrap().flatten() {
        println!("cargo:rerun-if-changed={}", entry.path().display());
    }
    println!("cargo:rerun-if-changed=tests/routines/reader_test.z80");
    println!("cargo:rerun-if-changed=tests/routines/ramplan.z80");
    let src = Path::new("tests/routines/reader_test.z80");
    let font_dir = out.join("ui_font");
    let args = [
        "-I",
        "../../kernel",
        "-I",
        "../../app/src",
        "-I",
        "../..",
        "-I",
        font_dir.to_str().unwrap(),
        "-L",
    ];
    let foreign = format!(
        "LIB_FONT_FINGERPRINT=${:04X}",
        mcglyph::z80::Table::builtin().fingerprint() ^ 1
    );
    for (name, defines) in [
        ("reader_test", &[][..]),
        ("reader_foreign", &[foreign.as_str()][..]),
        ("reader_kernel_test", &["WITH_KERNEL"][..]),
        (
            "reader_moved",
            &[
                "LIB_STATE=$B000",
                "LIB_BOUNCE=$F800",
                "LIB_SPARE_PAGE=5",
                "FM_RAM_SIZE=$1000",
            ][..],
        ),
        (
            "reader_straddle",
            &["LIB_BOUNCE=$FE80", "LIB_BOUNCE_ANYWHERE"][..],
        ),
        ("pw_test", &["WITH_PW"][..]),
        (
            "eg_test",
            &[
                "WITH_ENGINE",
                "LIB_NO_FIND",
                "LIB_STATE=$A900",
                "EG_FIXED=$B000",
                "IMAGE_ORG=$3000",
            ][..],
        ),
        (
            "eg_fixed_test",
            &[
                "WITH_ENGINE",
                "LIB_NO_FIND",
                "LIB_STATE=$A900",
                "EG_FIXED=$B000",
                "EG_FIXED_BASE=$8100",
                "IMAGE_ORG=$3000",
            ][..],
        ),
        (
            "pw_kernel_test",
            &["WITH_PW", "WITH_KERNEL", "IMAGE_ORG=$3000"][..],
        ),
    ] {
        spasm(src, &out.join(format!("{name}.bin")), defines, &args);
    }
    let mut fm_args = args.to_vec();
    fm_args.extend(["-I", "../../ui"]);
    for entry in fs::read_dir("../../fm").unwrap().flatten() {
        println!("cargo:rerun-if-changed={}", entry.path().display());
    }
    spasm(
        src,
        &out.join("fm_test.bin"),
        &["WITH_FM", "IMAGE_ORG=$1000"],
        &fm_args,
    );
    spasm(
        src,
        &out.join("fm_pw_test.bin"),
        &[
            "WITH_FM",
            "WITH_PW",
            "PW_NO_GOAL",
            "LIB_NO_TYPECODES",
            "IMAGE_ORG=$0900",
        ],
        &fm_args,
    );
    spasm(
        src,
        &out.join("fm_short.bin"),
        &["WITH_FM", "IMAGE_ORG=$1000", "FM_RUN_MAX=8"],
        &fm_args,
    );
    for (defines, refusal) in [
        (&["FM_RUN_MAX=1"][..], None),
        (&["FM_RUN_MAX=127"][..], None),
        (&["FM_RUN_MAX=0"][..], Some("FM_RUN_MAX must be 1 to 128")),
        (&["FM_RUN_MAX=129"][..], Some("FM_RUN_MAX must be 1 to 128")),
        (
            &["FM_LOW=$C500", "FM_LOW_SIZE=$1100"][..],
            Some("FM_LOW must not start below KERNEL_RAM_LOW + $100"),
        ),
        (&["FM_LOW=$C600", "FM_LOW_SIZE=$1100"][..], None),
        (
            &["FM_LOW=$C700", "FM_LOW_SIZE=$1100"][..],
            Some("FM_LOW runs outside the kernel's low region"),
        ),
        (
            &["FM_LOW=$C800", "FM_LOW_SIZE=$1100"][..],
            Some("the statement headers must stay off the kernel's stack page"),
        ),
        (&["FM_RAM_SIZE=$1E00"][..], None),
        (&["FM_VARS_SIZE=$100"][..], None),
        (&["FM_RAM_SIZE=$1F00"][..], None),
        (&["FM_RAM=$E000"][..], None),
        (&["FM_LOW_SIZE=$1100"][..], None),
        (
            &["FM_LOW_SIZE=$10FF"][..],
            Some("FM_LOW_SIZE in ram_map.inc is smaller than what fm lays out"),
        ),
        (
            &["FM_LOW=$C800", "FM_LOW_SIZE=$F00"][..],
            Some("the statement headers must stay off the kernel's stack page"),
        ),
        (
            &["FM_LOW=$C7F0", "FM_LOW_SIZE=$F00"][..],
            Some("FM_LOW must be a multiple of $100"),
        ),
        (
            &["FM_LOW_SIZE=$C7F"][..],
            Some("FM_LOW_SIZE in ram_map.inc is smaller than what fm lays out"),
        ),
        (
            &["FM_LOW=$C680", "FM_LOW_SIZE=$1000"][..],
            Some("FM_LOW must be a multiple of $100"),
        ),
        (
            &["FM_RAM_SIZE=$1DFF"][..],
            Some("FM_RAM_SIZE in ram_map.inc is smaller than what fm lays out"),
        ),
        (
            &["FM_RAM=$DF80"][..],
            Some("FM_RAM must be a multiple of $100"),
        ),
        (
            &["FM_VARS_SIZE=$101"][..],
            Some("FM_VARS_SIZE must leave the stack at FM_RAM + $100 alone"),
        ),
    ] {
        let mut defines = defines.to_vec();
        defines.extend(["WITH_FM", "IMAGE_ORG=$1000"]);
        expect(src, &out.join("fm_probe.bin"), &defines, &fm_args, refusal);
    }
    spasm(
        Path::new("tests/routines/ramplan.z80"),
        &out.join("ramplan.bin"),
        &[],
        &["-I", "../../app/src", "-I", "../..", "-L"],
    );
    let regions = "LIB_BOUNCE must lie inside the kernel's saved symbols buffer";
    for (defines, refusal) in [
        (&[][..], None),
        (&["LIB_BOUNCE=$F300", "FM_RAM_SIZE=$1400"][..], None),
        (&["LIB_BOUNCE=$F800", "FM_RAM_SIZE=$1400"][..], None),
        (&["LIB_BOUNCE=$C500"][..], Some(regions)),
        (&["LIB_BOUNCE=$D600"][..], Some(regions)),
        (&["LIB_BOUNCE=$DF00"][..], Some(regions)),
        (&["LIB_BOUNCE=$F200"][..], Some(regions)),
        (&["KERNEL_RAM_LOW=$EE00", "KERNEL_RAM_HIGH=$C100"][..], None),
        (
            &[
                "KERNEL_RAM_LOW=$EE00",
                "KERNEL_RAM_HIGH=$C100",
                "LIB_BOUNCE=$E100",
            ][..],
            Some(regions),
        ),
        (
            &["LIB_STATE_SIZE=$2D4"][..],
            Some("the reader's state overlaps, leaves a gap, or runs past LIB_STATE_SIZE"),
        ),
        (&["LIB_BOUNCE=$FE80", "LIB_BOUNCE_ANYWHERE"][..], None),
        (
            &["LIB_BOUNCE=$BF00"][..],
            Some("LIB_BOUNCE must be in bank C"),
        ),
        (
            &["LIB_BOUNCE=$FF80"][..],
            Some("LIB_BOUNCE must leave 256 bytes below $10000"),
        ),
        (&["LIB_BOUNCE=$C400"][..], Some(regions)),
        (&["LIB_BOUNCE=$DE80"][..], Some(regions)),
        (&["LIB_BOUNCE=$FE80"][..], Some(regions)),
        (
            &["LIB_STATE=$7F00"][..],
            Some("LIB_STATE must be in bank B"),
        ),
        (
            &["LIB_STATE=$BE00"][..],
            Some("LIB_STATE and its index must end below $C000"),
        ),
        (
            &["LIB_SPARE_PAGE=8"][..],
            Some("LIB_SPARE_PAGE must be a RAM page"),
        ),
        (
            &["FONT_AFTER_LIB"][..],
            Some("UI_FONT_FINGERPRINT must be defined before lib/lib.z80"),
        ),
    ] {
        match (
            spasm_try(src, &out.join("reader_probe.bin"), defines, &args),
            refusal,
        ) {
            (Ok(()), None) => {}
            (Err(why), Some(want)) if why.contains(want) => {}
            (got, _) => fail(&format!(
                "assembling the reader with {defines:?} gave {got:?}, wanted {}",
                refusal.map_or("success", |want| want)
            )),
        }
    }
}

/// Assembles `source` with `defines` and requires success for `None`, or the message for `Some`.
fn expect(source: &Path, out: &Path, defines: &[&str], args: &[&str], want: Option<&str>) {
    match (spasm_try(source, out, defines, args), want) {
        (Ok(()), None) => {}
        (Err(why), Some(want)) if why.contains(want) => {}
        (got, _) => fail(&format!(
            "assembling {} with {defines:?} gave {got:?}, wanted {}",
            source.display(),
            want.unwrap_or("success")
        )),
    }
}

/// The far call's scratch, moved clear of the bytes after KD_SCRATCH that the layouts below grow into.
const FAR_ASIDE: &str = "FAR_VARS=$9C00";
const STAGE_ASIDE: &str = "APP_STAGE=$8930";

/// Each probe refuses RAM of its own that leaves bank B, overlaps another of its regions or overlaps
/// a map region its image links, and accepts the default addresses and a move clear of them. Each
/// size is pinned by the highest base that assembles and the next one up that does not. The checks
/// sit at the end of the image, so the canvas, fm, the reader and the kernel driver are each
/// included before the probe's regions and between its regions and its checks.
fn assemble_probe_ram_probes(out: &Path) {
    for f in ["sparecheck.z80", "ramcheck.inc", "storeguard.inc"] {
        println!("cargo:rerun-if-changed=../../probe/{f}");
    }
    let args = [
        "-I",
        "../../app/src",
        "-I",
        "../../probe",
        "-I",
        "../../kernel",
        "-I",
        "../../ui",
        "-I",
        "../..",
    ];
    let bank = |probe: &str| format!("{probe}'s RAM runs past bank B");
    let parts = [
        ("ui/ram.inc", "RAM overlaps UI_VARS", "S_PORT5=$86F0"),
        ("ui/ram.inc", "RAM overlaps UI_FRAME", "S_PORT5=$9340"),
        ("fm/ram.inc", "RAM overlaps FM_SCRATCH", "S_PORT5=$8710"),
        ("lib/ram.inc", "RAM overlaps LIB_STATE", "S_PORT5=$98A0"),
    ];
    for (probe, top, size) in [("ramprobe", "$BFE8", 24), ("sparecheck", "$BFED", 19)] {
        let source = Path::new("../../probe").join(format!("{probe}.z80"));
        let bin = out.join("probe_ram_probe.bin");
        let ok = |d: &[&str]| expect(&source, &bin, d, &args, None);
        let fails = |d: &[&str], want: &str| expect(&source, &bin, d, &args, Some(want));
        ok(&[]);
        ok(&["S_PORT5=$8000"]);
        ok(&[&format!("S_PORT5={top}")]);
        let past = format!("S_PORT5=${:X}", 0xC000 - size + 1);
        fails(&[&past], &bank(probe));
        fails(&["S_PORT5=$7FFF"], &bank(probe));
        let wrapper = out.join(format!("{probe}_parts_probe.z80"));
        for (part, want, define) in parts {
            fs::write(
                &wrapper,
                format!("#include \"{part}\"\n#include \"{probe}.z80\"\n"),
            )
            .unwrap();
            expect(&wrapper, &bin, &[], &args, None);
            expect(
                &wrapper,
                &bin,
                &[define],
                &args,
                Some(&format!("the probe's {want}")),
            );
        }
        fs::write(&wrapper, format!("#include \"{probe}.z80\"\n")).unwrap();
        expect(
            &wrapper,
            &bin,
            &["KD_NEXT"],
            &args,
            Some("the probe's RAM overlaps KD_SCRATCH"),
        );
        expect(&wrapper, &bin, &["KD_NEXT", "S_PORT5=$9B80"], &args, None);
    }

    let driver = fs::read_to_string("tests/routines/kerncheck_test.z80").unwrap();
    let driver_bare = driver.replacen("#include \"equates.inc\"\n", "", 1);
    let equates = "#include \"equates.inc\"\n";
    let store = "#include \"storeram.inc\"\n";
    let guard = "#include \"storeguard.inc\"\n";
    let ui = "RAM overlaps UI_VARS";
    let frame = "RAM overlaps UI_FRAME";
    let fm = "RAM overlaps FM_SCRATCH";
    let reader = "RAM overlaps LIB_STATE";
    let kd = "RAM overlaps KD_SCRATCH";
    type Case<'a> = (Vec<&'a str>, Option<&'a str>);
    let images: Vec<(&str, String, String, Vec<Case>)> = vec![
        (
            "canvas",
            format!("{equates}#include \"ui/ram.inc\"\n{store}{guard}"),
            format!("{equates}{store}#include \"ui/ram.inc\"\n{guard}"),
            vec![
                (vec!["SCRIPT=$8C00"], None),
                (vec![], Some(ui)),
                (vec!["SCRIPT=$8C00", "STATE=$86F0"], Some(ui)),
                (vec!["SCRIPT=$8C00", "LOG=$86F0"], Some(ui)),
                (vec!["SCRIPT=$9340"], Some(frame)),
                (vec!["SCRIPT=$8C00", "STATE=$9340"], Some(frame)),
                (vec!["SCRIPT=$8C00", "LOG=$9340"], Some(frame)),
            ],
        ),
        (
            "fm",
            format!("{equates}#include \"fm/ram.inc\"\n{store}{guard}"),
            format!("{equates}{store}#include \"fm/ram.inc\"\n{guard}"),
            vec![
                (vec!["SCRIPT=$8C00"], None),
                (vec![], Some(fm)),
                (vec!["SCRIPT=$8C00", "STATE=$8710"], Some(fm)),
                (vec!["SCRIPT=$8C00", "LOG=$8710"], Some(fm)),
            ],
        ),
        (
            "reader",
            format!("{equates}#include \"lib/ram.inc\"\n{store}{guard}"),
            format!("{equates}{store}#include \"lib/ram.inc\"\n{guard}"),
            vec![
                (vec!["LOG=$9B80"], None),
                (vec![], Some(reader)),
                (vec!["LOG=$9B80", "STATE=$98A0"], Some(reader)),
                (vec!["LOG=$9B80", "SCRIPT=$98A0"], Some(reader)),
            ],
        ),
        (
            "driver",
            format!("{driver}{store}{guard}"),
            format!("{equates}{store}{driver_bare}{guard}"),
            vec![
                (vec!["LOG=$9B80"], None),
                (vec![], Some(kd)),
                (vec!["LOG=$9B80", "STATE=$9880"], Some(kd)),
                (vec!["LOG=$9B80", "SCRIPT=$9880"], Some(kd)),
            ],
        ),
    ];
    for (name, before, after, cases) in &images {
        let bin = out.join(format!("store_{name}_probe.bin"));
        for (order, text) in [("before", before), ("after", after)] {
            let source = out.join(format!("store_{name}_{order}_probe.z80"));
            fs::write(&source, text).unwrap();
            for (defines, want) in cases {
                expect(&source, &bin, defines, &args, *want);
            }
        }
    }

    let real = Path::new("../../probe/storecheck.z80");
    let real_bin = out.join("store_real_probe.bin");
    expect(real, &real_bin, &[], &args, None);
    expect(
        real,
        &real_bin,
        &["STATE=$9340"],
        &args,
        Some("storecheck's RAM overlaps UI_FRAME"),
    );

    let source = out.join("store_alone_probe.z80");
    fs::write(&source, format!("{equates}{store}{guard}")).unwrap();
    let bin = out.join("store_alone_probe.bin");
    let past = |what: &str| format!("storecheck's {what} runs past bank B");
    let top = |size: u32| format!("${:X}", 0xC000 - size);
    let over = |size: u32| format!("${:X}", 0xC000 - size + 1);
    for (name, size) in [("SCRIPT", 640), ("STATE", 99), ("LOG", 766)] {
        let ok = [format!("{name}={}", top(size)), format!("{name}=$8000")];
        let bad = [format!("{name}={}", over(size)), format!("{name}=$7FFF")];
        for d in &ok {
            expect(&source, &bin, &[d], &args, None);
        }
        for d in &bad {
            expect(&source, &bin, &[d], &args, Some(&past(name)));
        }
        expect(
            &source,
            &bin,
            &[&format!("{name}=$9340")],
            &args,
            Some("storecheck's RAM overlaps UI_FRAME"),
        );
    }
    expect(&source, &bin, &[], &args, None);
    for (defines, want) in [
        (
            &["STATE=$8700"][..],
            "storecheck's SCRIPT and STATE overlap",
        ),
        (&["LOG=$8700"][..], "storecheck's SCRIPT and LOG overlap"),
        (&["STATE=$9880"][..], "storecheck's STATE and LOG overlap"),
    ] {
        expect(&source, &bin, defines, &args, Some(want));
    }
}

/// Each layout refuses a variable at an offset already taken, inside another, past the region and
/// after an undeclared gap, and accepts one that follows the last or follows declared padding; an
/// image that includes equates.inc refuses a map that disagrees with the OS names.
fn assemble_layout_probes(out: &Path) {
    println!("cargo:rerun-if-changed=../../app/src/equates.inc");
    let probe_args = [
        "-I",
        "../../app/src",
        "-I",
        "../../probe",
        "-I",
        "../../kernel",
    ];
    let driver = Path::new("tests/routines/kerncheck_test.z80");
    for (defines, want) in [
        (
            &["UI_FRAME=$9400"][..],
            "UI_FRAME in ram_map.inc must be plotSScreen",
        ),
        (
            &["KD_SCRATCH=$9880"][..],
            "KD_SCRATCH in ram_map.inc must be appBackUpScreen",
        ),
        (
            &["SCR_VARS=$90D4"][..],
            "SCR_VARS in ram_map.inc must be smallEditRAM",
        ),
        (
            &["SCR_VARS_SIZE=109"][..],
            "SCR_VARS in ram_map.inc must end where XFact starts",
        ),
        (
            &["SCR_STACK=$966F"][..],
            "SCR_STACK in ram_map.inc must be cmdShadow",
        ),
        (
            &["SCR_STACK_SIZE=129"][..],
            "SCR_STACK in ram_map.inc must end where cmdShadCur starts",
        ),
        (
            &["HOME_STATE=$96F0"][..],
            "HOME_STATE in ram_map.inc must start at cmdShadCur",
        ),
        (
            &["HOME_STATE_SIZE=1"][..],
            "HOME_STATE in ram_map.inc must be the two bytes of cmdShadCur",
        ),
        (
            &["HOME_STATE_SIZE=3"][..],
            "HOME_STATE in ram_map.inc must be the two bytes of cmdShadCur",
        ),
        (
            &["HOME_PENDING=$96F5"][..],
            "HOME_PENDING in ram_map.inc must start at editTop",
        ),
        (
            &["HOME_PENDING_LEN=3"][..],
            "HOME_PENDING_LEN in ram_map.inc must cover editTop and editCursor",
        ),
        (
            &["HOME_PENDING_LEN=5"][..],
            "HOME_PENDING_LEN in ram_map.inc must cover editTop and editCursor",
        ),
    ] {
        expect(
            driver,
            &out.join("equates_probe.bin"),
            defines,
            &probe_args,
            Some(want),
        );
    }

    let font_dir = out.join("ui_font");
    let font = font_dir.to_str().unwrap();
    let ui_args = [
        "-I",
        "../../ui",
        "-I",
        "../..",
        "-I",
        "../../app/src",
        "-I",
        font,
    ];
    let reader_args = [
        "-I",
        "../../kernel",
        "-I",
        "../../app/src",
        "-I",
        "../..",
        "-I",
        font,
    ];
    let reader = fs::read_to_string("tests/routines/reader_test.z80").unwrap();
    let driver_source = fs::read_to_string(driver).unwrap();
    for (prefix, base, args, size, end, message) in [
        (
            "UI",
            "#include \"ui/ram.inc\"\n".to_string(),
            &ui_args[..],
            "UI_VARS_SIZE=$30",
            0x1A,
            "the UI variables overlap, leave a gap, or run past UI_VARS_SIZE",
        ),
        (
            "FM",
            "#include \"fm/ram.inc\"\n".to_string(),
            &ui_args[..],
            "FM_VARS_SIZE=$EE",
            0xEA,
            "the fm variables overlap, leave a gap, or run past FM_VARS_SIZE",
        ),
        (
            "KD",
            driver_source,
            &probe_args[..],
            "KD_SCRATCH_SIZE=40",
            36,
            "the driver's scratch overlaps, leaves a gap, or runs past KD_SCRATCH_SIZE",
        ),
        (
            "LR",
            reader,
            &reader_args[..],
            "LIB_STATE_SIZE=$2E0",
            0x2D5,
            "the reader's state overlaps, leaves a gap, or runs past LIB_STATE_SIZE",
        ),
    ] {
        let source = out.join(format!("{prefix}_layout_probe.z80"));
        let go_back = format!("{prefix}_AT must not go back");
        let go_past = format!("{prefix}_AT must not go back or past");
        for (lines, defines, want) in [
            (
                format!("{prefix}_VAR(probe_next, ${end:X}, 1)"),
                vec![size, FAR_ASIDE, STAGE_ASIDE],
                None,
            ),
            (
                format!(
                    "{prefix}_AT(${:X})\n{prefix}_VAR(probe_next, ${:X}, 1)",
                    end + 2,
                    end + 2
                ),
                vec![size, FAR_ASIDE, STAGE_ASIDE],
                None,
            ),
            (
                format!("{prefix}_VAR(probe_same, ${:X}, 1)", end - 1),
                vec![size, FAR_ASIDE, STAGE_ASIDE],
                Some(message),
            ),
            (
                format!("{prefix}_VAR(probe_inside, $1, 1)"),
                vec![size, FAR_ASIDE, STAGE_ASIDE],
                Some(message),
            ),
            (
                format!("{prefix}_VAR(probe_gap, ${:X}, 1)", end + 2),
                vec![size, FAR_ASIDE, STAGE_ASIDE],
                Some(message),
            ),
            (
                format!("{prefix}_VAR(probe_past, ${end:X}, 1)"),
                vec![FAR_ASIDE],
                Some(message),
            ),
            (
                format!("{prefix}_AT($0)"),
                vec![size, FAR_ASIDE, STAGE_ASIDE],
                Some(go_back.as_str()),
            ),
            (
                format!("{prefix}_AT(${:X})", end + 1),
                vec![FAR_ASIDE],
                Some(go_past.as_str()),
            ),
            (format!("{prefix}_AT(${end:X})"), vec![FAR_ASIDE], None),
        ] {
            fs::write(&source, format!("{base}\n{lines}\n")).unwrap();
            expect(&source, &out.join("layout_probe.bin"), &defines, args, want);
        }
    }
}

/// The cross-page call's image and the pages tests, and the checks its include and its RAM carry.
fn assemble_far_call(out: &Path) {
    for f in [
        "../../probe/pagecheck.z80",
        "../../probe/ramcheck.inc",
        "../../app/src/farcall.inc",
        "../../app/src/ram_map.inc",
    ] {
        println!("cargo:rerun-if-changed={f}");
    }
    let args = ["-I", "../../app/src", "-I", "../../probe", "-L"];
    let pagecheck = Path::new("../../probe/pagecheck.z80");
    spasm(pagecheck, &out.join("pagecheck.8xk"), &[], &args);

    let probe = out.join("far_probe.z80");
    let probe_out = out.join("far_probe.bin");
    let at = |fill: &str, lines: &str| {
        format!(".org 4000h\n.fill {fill} - $, 0\n#include \"farcall.inc\"\n{lines}\n")
    };
    let misplaced = "farcall.inc must be included at FAR_CALL";
    for (source, defines, want) in [
        (at("4083h", ""), &[][..], None),
        (at("4082h", ""), &[][..], Some(misplaced)),
        (at("4084h", ""), &[][..], Some(misplaced)),
        (at("4000h", ""), &[][..], Some(misplaced)),
        (
            format!("#define FAR_PAD\n{}", at("4010h", "")),
            &[][..],
            None,
        ),
        (
            format!("#define FAR_PAD\n{}", at("4090h", "")),
            &[][..],
            Some(misplaced),
        ),
    ] {
        fs::write(&probe, source).unwrap();
        expect(&probe, &probe_out, defines, &args[..4], want);
    }

    let map = out.join("far_map_probe.z80");
    fs::write(&map, "#include \"ram_map.inc\"\n").unwrap();
    for (defines, want) in [
        (&[][..], None),
        (&["FAR_VARS_SIZE=5"][..], None),
        (
            &["FAR_VARS=$9897"][..],
            Some("FAR_VARS and LIB_STATE overlap"),
        ),
        (&["KD_SCRATCH_SIZE=36"][..], None),
        (
            &["KD_SCRATCH_SIZE=37"][..],
            Some("FAR_VARS and KD_SCRATCH overlap"),
        ),
        (
            &["FAR_VARS=$9895"][..],
            Some("FAR_VARS and KD_SCRATCH overlap"),
        ),
        (
            &["FAR_VARS=$9898"][..],
            Some("FAR_VARS and LIB_STATE overlap"),
        ),
        (
            &["FAR_VARS=$86F0"][..],
            Some("FAR_VARS and UI_VARS overlap"),
        ),
        (
            &["FAR_VARS=$8800"][..],
            Some("FM_SCRATCH and FAR_VARS overlap"),
        ),
        (
            &["FAR_VARS=$9340"][..],
            Some("FAR_VARS and UI_FRAME overlap"),
        ),
        (
            &["FAR_VARS=$9880"][..],
            Some("FAR_VARS and KD_SCRATCH overlap"),
        ),
        (
            &["FAR_VARS=$989A"][..],
            Some("FAR_VARS and LIB_STATE overlap"),
        ),
        (
            &["FAR_VARS_SIZE=7"][..],
            Some("FAR_VARS and LIB_STATE overlap"),
        ),
        (&["FAR_VARS=$BFFA"][..], None),
        (&["FAR_VARS=$BFFB"][..], Some("FAR_VARS runs past bank B")),
        (&["FAR_VARS=$BFFE"][..], Some("FAR_VARS runs past bank B")),
    ] {
        expect(&map, &probe_out, defines, &["-I", "../../app/src"], want);
    }

    let layout =
        "the far call variables overlap, leave a gap, or run past FAR_VARS_SIZE in ram_map.inc";
    let go_back = "FAR_AT must not go back or past FAR_VARS_SIZE in ram_map.inc";
    for (lines, defines, want) in [
        (
            "FAR_VAR(probe_next, $6, 1)",
            &["FAR_VARS_SIZE=7", "LIB_STATE=$98A0"][..],
            None,
        ),
        (
            "FAR_AT($7)\nFAR_VAR(probe_next, $7, 1)",
            &["FAR_VARS_SIZE=8", "LIB_STATE=$98A0"][..],
            None,
        ),
        ("FAR_VAR(probe_same, $3, 1)", &[][..], Some(layout)),
        ("FAR_VAR(probe_inside, $1, 1)", &[][..], Some(layout)),
        (
            "FAR_VAR(probe_gap, $7, 1)",
            &["FAR_VARS_SIZE=8", "LIB_STATE=$98A0"][..],
            Some(layout),
        ),
        ("FAR_VAR(probe_past, $6, 1)", &[][..], Some(layout)),
        ("FAR_VAR(probe_back, $5, 1)", &[][..], Some(layout)),
        ("FAR_AT($0)", &[][..], Some(go_back)),
        ("FAR_AT($5)", &[][..], Some(go_back)),
        ("FAR_AT($7)", &[][..], Some(go_back)),
        ("FAR_AT($6)", &[][..], None),
    ] {
        fs::write(&probe, at("4083h", lines)).unwrap();
        expect(&probe, &probe_out, defines, &args[..4], want);
    }

    let app = out.join("pagecheck_ram_probe.z80");
    let layout = "the pagecheck variables overlap, leave a gap, or run past the stack";
    let go_back = "PC_AT must not go back or past the stack";
    for (lines, defines, want) in [
        ("", &[][..], None),
        ("PC_VAR(probe_next, $148, 1)", &[][..], Some(layout)),
        ("PC_VAR(probe_same, $147, 1)", &[][..], Some(layout)),
        ("PC_VAR(probe_overlap, $146, 1)", &[][..], Some(layout)),
        ("PC_AT($0)", &[][..], Some(go_back)),
        ("PC_AT($149)", &[][..], Some(go_back)),
        ("PC_AT($148)", &[][..], None),
    ] {
        fs::write(&app, format!("#include \"pagecheck.z80\"\n{lines}\n")).unwrap();
        expect(&app, &probe_out, defines, &args[..4], want);
    }

    let probe_args = [
        "-I",
        "../../app/src",
        "-I",
        "../../probe",
        "-I",
        "../../kernel",
        "-I",
        "../../ui",
        "-I",
        "../..",
    ];
    let bank = "pagecheck's RAM runs past bank B";
    let ok = |d: &[&str]| expect(pagecheck, &probe_out, d, &probe_args, None);
    let fails = |d: &[&str], want: &str| expect(pagecheck, &probe_out, d, &probe_args, Some(want));
    ok(&[]);
    ok(&["PC_RAM=$8000"]);
    ok(&["PC_RAM=$BE38"]);
    fails(&["PC_RAM=$BE39"], bank);
    fails(&["PC_RAM=$7FFF"], bank);
    let far = "the probe's RAM overlaps FAR_VARS";
    ok(&["PC_RAM=$96CE"]);
    fails(&["PC_RAM=$96CF"], far);
    fails(&["PC_RAM=$9896"], far);
    fails(&["PC_RAM=$989B"], far);
    ok(&["PC_RAM=$989C"]);
    let wrapper = out.join("pagecheck_parts_probe.z80");
    for (part, want, define) in [
        ("ui/ram.inc", "RAM overlaps UI_VARS", "PC_RAM=$86F0"),
        ("ui/ram.inc", "RAM overlaps UI_FRAME", "PC_RAM=$9340"),
        ("fm/ram.inc", "RAM overlaps FM_SCRATCH", "PC_RAM=$8710"),
        ("lib/ram.inc", "RAM overlaps LIB_STATE", "PC_RAM=$98A0"),
    ] {
        fs::write(
            &wrapper,
            format!("#include \"{part}\"\n#include \"pagecheck.z80\"\n"),
        )
        .unwrap();
        expect(&wrapper, &probe_out, &[], &probe_args, None);
        let want = format!("the probe's {want}");
        expect(&wrapper, &probe_out, &[define], &probe_args, Some(&want));
    }
    fs::write(&wrapper, "#include \"pagecheck.z80\"\n").unwrap();
    let kd = "the probe's RAM overlaps KD_SCRATCH";
    expect(
        &wrapper,
        &probe_out,
        &["KD_NEXT", "PC_RAM=$9880"],
        &probe_args,
        Some(kd),
    );
    expect(
        &wrapper,
        &probe_out,
        &["KD_NEXT", "PC_RAM=$9B80"],
        &probe_args,
        None,
    );
}

/// An app of one to five pages that records the ports it is entered with.
fn assemble_page_ports(out: &Path) {
    for pages in 1..=5 {
        spasm(
            &Path::new("tests/routines").join("page_ports.z80"),
            &out.join(format!("page_ports{pages}.8xk")),
            &[&format!("PAGES={pages}")],
            &["-I", "../../app/src"],
        );
    }
}

/// The apps that wait for keys: one logging what the OS's `_GetKey` returns, one running
/// `app_key` over the canvas, one driving `app_key_waiting` and `app_key` in rounds.
fn assemble_key_apps(out: &Path) {
    println!("cargo:rerun-if-changed=../../app/src/keys.inc");
    let font_dir = out.join("ui_font");
    let include = [
        "-I",
        "../../app/src",
        "-I",
        "../../ui",
        "-I",
        "../..",
        "-I",
        font_dir.to_str().unwrap(),
        "-L",
    ];
    for (src, name) in [
        ("get_key_log", "get_key_log"),
        ("keys_app", "keys_app"),
        ("keys_wait_app", "keys_wait_app"),
    ] {
        spasm(
            &Path::new("tests/routines").join(format!("{src}.z80")),
            &out.join(format!("{name}.8xk")),
            &[],
            &include,
        );
    }
}
