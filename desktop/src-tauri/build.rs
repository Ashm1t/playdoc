use std::{fs, path::Path};

fn main() {
    // The deck preview draws with the phone's own icons and geometry. Only ../ui goes into the app,
    // so the one file they share is copied there. The copy is not kept in git.
    let from = Path::new("../../web/shared/deck-shape.js");
    let to = Path::new("../ui/shared/deck-shape.js");
    println!("cargo:rerun-if-changed={}", from.display());
    println!("cargo:rerun-if-changed={}", to.display());
    let source = fs::read(from).expect("web/shared/deck-shape.js is missing");
    if fs::read(to).ok().as_ref() != Some(&source) {
        fs::create_dir_all(to.parent().unwrap()).expect("cannot create desktop/ui/shared");
        fs::write(to, &source).expect("cannot write desktop/ui/shared/deck-shape.js");
    }
    tauri_build::build()
}
