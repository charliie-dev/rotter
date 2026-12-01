//! Compiles csrc/yaml.c, which bounds tree-sitter-yaml's scanner state (issue #28). It reads the
//! runtime's own `TSLanguage` definition from the tree-sitter crate (`links = "tree-sitter"`
//! exports its include directory; the definition sits in `src/` beside it).

use std::env;
use std::fs;
use std::path::PathBuf;

/// The versions whose `TSLanguage` definitions were compared and found identical: csrc/yaml.c
/// copies the grammar's struct with the runtime's definition, which reads past the grammar's
/// static, or copies too little, once the two differ.
const CHECKED: [&str; 2] = ["tree-sitter = \"=0.27.0\"", "tree-sitter-yaml = \"=0.7.2\""];

fn main() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=csrc/yaml.c");
    let manifest = fs::read_to_string("Cargo.toml").expect("Cargo.toml is readable");
    for pin in CHECKED {
        assert!(
            manifest.lines().any(|line| line.trim() == pin),
            "Cargo.toml no longer pins `{pin}`: compare TSLanguage in tree-sitter's src/parser.h \
             with tree-sitter-yaml's src/tree_sitter/parser.h, then update CHECKED in build.rs"
        );
    }
    let include = PathBuf::from(
        env::var("DEP_TREE_SITTER_INCLUDE")
            .expect("the tree-sitter crate exports its include path"),
    );
    cc::Build::new()
        .std("c11")
        .include(include.join("..").join("src"))
        .file("csrc/yaml.c")
        .warnings(true)
        .compile("rotter-yaml");
}
