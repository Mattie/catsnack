use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("manifest directory"));
    let repository = manifest.join("../..");
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("build output directory"));

    for name in ["LICENSE-MIT", "THIRD_PARTY-LICENSES.html"] {
        let source = repository.join(name);
        println!("cargo:rerun-if-changed={}", source.display());
        fs::copy(&source, output.join(name)).unwrap_or_else(|error| {
            panic!(
                "could not stage {} for the Python wheel: {error}",
                source.display()
            )
        });
    }
}
