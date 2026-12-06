use super::inspect::kept;
use super::{fail, parse_source, read, unusable};
use mcpack::library::{self, check};
use mcpack::manifest::{Manifest, Pin};
use mcpack::mm::{Database, StmtId};
use mcpack::{build as plan, page};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn pack_checked(db: &Database, kept: &[StmtId], output: &Path) -> Result<ExitCode, ExitCode> {
    let bytes = library::pack(db, kept).map_err(|e| fail(format_args!("{e:?}")))?;
    let assertions = check(&bytes).map_err(fail)?;
    std::fs::write(output, &bytes)
        .map_err(|e| unusable(format_args!("{}: {e}", output.display())))?;
    println!(
        "{assertions} assertions, {} bytes, {} pages of {} bytes",
        bytes.len(),
        bytes.len().div_ceil(library::CHUNK),
        library::CHUNK
    );
    if let Ok(decoded) = library::decode(&bytes) {
        print_sections(&decoded);
    }
    Ok(ExitCode::SUCCESS)
}

fn print_sections(library: &library::Library) {
    let Some(sections) = &library.sections else {
        return;
    };
    let size = |id| {
        let entry = sections.table.iter().find(|e| e.id == id);
        entry.map_or(0, |e| e.length)
    };
    if let Some(titles) = &sections.titles {
        println!(
            "titles: {} bytes, {} titles",
            size(library::TITLES),
            titles.len()
        );
    }
    if let Some(map) = &sections.glyphs {
        let symbols = map.symbols.len();
        println!(
            "glyph map: {} bytes, {symbols} symbols",
            size(library::GLYPHS)
        );
    }
    match &sections.trees {
        Some(trees) => println!(
            "parse trees: {} bytes, {} syntax axioms, largest tree {} nodes, {} statements without a tree",
            size(library::TREES),
            trees.syntax.len(),
            trees.largest(),
            trees.without_tree()
        ),
        None => println!("parse trees: none, the database has no grammar"),
    }
    if let Some(shapes) = &sections.shapes {
        println!(
            "shapes: {} bytes, {} syntax axioms",
            size(library::SHAPES),
            shapes.axioms.len()
        );
    }
    if let Some(kinds) = &sections.kinds {
        let theorems = kinds.theorems.iter().filter(|&&t| t).count();
        println!(
            "kinds: {} bytes, {theorems} theorems, {} axioms",
            size(library::KINDS),
            kinds.theorems.len() - theorems
        );
    }
    if let Some(order) = &sections.label_order {
        println!(
            "label order: {} bytes, {} assertions",
            size(library::LABEL_ORDER),
            order.numbers.len()
        );
    }
    if let Some(order) = &sections.candidate_order {
        let runs = order.starts.windows(2).filter(|w| w[0] < w[1]).count();
        println!(
            "candidate order: {} bytes, {} entries, {runs} syntax axioms with a run",
            size(library::CANDIDATE_ORDER),
            order.entries.len()
        );
    }
}

pub fn pack(db: &Database, roots: &[String], output: &Path) -> Result<ExitCode, ExitCode> {
    pack_checked(db, &kept(db, roots)?, output)
}

fn manifest_and_pin(path: &Path) -> Result<(Manifest, Pin), ExitCode> {
    let manifest = Manifest::load(path).map_err(unusable)?;
    let pin = Pin::load(path).map_err(unusable)?;
    Ok((manifest, pin))
}

pub fn build(manifest: &Path, database: &Path, output: &Path) -> Result<ExitCode, ExitCode> {
    let (manifest, pin) = manifest_and_pin(manifest)?;
    let src = read(database)?;
    pin.check(&src)
        .map_err(|e| unusable(format_args!("{}: {e}", database.display())))?;
    let db = parse_source(database, src)?;
    let kept = plan::closure(&db, &manifest).map_err(|e| {
        if e.is_bad_input() {
            unusable(e)
        } else {
            fail(e)
        }
    })?;
    pack_checked(&db, &kept, output)
}

pub fn doc(
    manifest: &Path,
    library: &Path,
    output: &Path,
    require_unicode: bool,
    require_meaning: bool,
) -> Result<ExitCode, ExitCode> {
    let (manifest, pin) = manifest_and_pin(manifest)?;
    let bytes = read(library)?;
    check(&bytes).map_err(|e| fail(format_args!("{}: {e}", library.display())))?;
    let broken = |e| fail(format_args!("{}: {e}", library.display()));
    let text = page::render(&manifest, &pin, &bytes).map_err(broken)?;
    let unmapped = page::unmapped(&bytes).map_err(broken)?;
    if require_unicode && !unmapped.is_empty() {
        return Err(fail(format_args!(
            "{}: no Unicode spelling for {}",
            library.display(),
            unmapped.join(" ")
        )));
    }
    let unexplained = page::unexplained(&bytes).map_err(broken)?;
    if require_meaning && !unexplained.is_empty() {
        return Err(fail(format_args!(
            "{}: no meaning for {}",
            library.display(),
            unexplained.join(" ")
        )));
    }
    std::fs::write(output, &text)
        .map_err(|e| unusable(format_args!("{}: {e}", output.display())))?;
    println!("{}: {} bytes", output.display(), text.len());
    Ok(ExitCode::SUCCESS)
}

fn read_libraries(
    manifests: &[PathBuf],
    libdir: &Path,
) -> Result<Vec<(Manifest, Vec<u8>)>, ExitCode> {
    let mut libraries = Vec::new();
    for path in manifests {
        let (manifest, _) = manifest_and_pin(path)?;
        let file = libdir.join(format!("{}.mclib", manifest.name));
        let bytes = read(&file)?;
        check(&bytes).map_err(|e| fail(format_args!("{}: {e}", file.display())))?;
        libraries.push((manifest, bytes));
    }
    Ok(libraries)
}

pub fn summary(manifests: &[PathBuf], libdir: &Path) -> Result<ExitCode, ExitCode> {
    let table = page::table(read_libraries(manifests, libdir)?).map_err(unusable)?;
    print!("{table}");
    Ok(ExitCode::SUCCESS)
}

pub fn stages(manifests: &[PathBuf], libdir: &Path) -> Result<ExitCode, ExitCode> {
    let stages = library::stages(read_libraries(manifests, libdir)?).map_err(fail)?;
    print!("{}", library::render_stages(&stages));
    Ok(ExitCode::SUCCESS)
}

pub fn export(library: &Path, output: &Path) -> Result<ExitCode, ExitCode> {
    let bytes = read(library)?;
    check(&bytes).map_err(|e| fail(format_args!("{}: {e}", library.display())))?;
    let text =
        library::export(&bytes).map_err(|e| fail(format_args!("{}: {e}", library.display())))?;
    std::fs::write(output, &text)
        .map_err(|e| unusable(format_args!("{}: {e}", output.display())))?;
    println!("{}: {} bytes", output.display(), text.len());
    Ok(ExitCode::SUCCESS)
}
