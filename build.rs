//! Compiles csrc/yaml.c, which bounds tree-sitter-yaml's scanner state (issue #28). It reads the
//! runtime's own `TSLanguage` definition from the tree-sitter crate (`links = "tree-sitter"`
//! exports its include directory; the definition sits in `src/` beside it).

use std::env;
use std::path::PathBuf;

fn main() {
    let include = PathBuf::from(
        env::var("DEP_TREE_SITTER_INCLUDE")
            .expect("the tree-sitter crate exports its include path"),
    );
    let runtime = include.join("..").join("src");
    println!("cargo:rerun-if-changed=csrc/yaml.c");
    cc::Build::new()
        .std("c11")
        .include(&runtime)
        .file("csrc/yaml.c")
        .warnings(true)
        .compile("rotter-yaml");
}
