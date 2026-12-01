use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

fn main() {
    println!("cargo::rerun-if-changed=database/migrations");
    println!("cargo::rerun-if-changed=Cargo.lock");

    embed_laravel_docs();
}

/// Embeds the Markdown guides that the installed `laravel-rust` crate ships, so the binary serves
/// the docs for exactly the framework version it was built with.
fn embed_laravel_docs() {
    let manifest = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("Cargo.toml");
    let output = Command::new(env::var("CARGO").unwrap())
        .args(["metadata", "--format-version", "1", "--manifest-path"])
        .arg(&manifest)
        .output()
        .expect("cargo metadata should run");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let package = metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|package| package["name"] == "laravel-rust")
        .expect("laravel-rust is a dependency");
    let version = package["version"].as_str().unwrap();
    let docs = PathBuf::from(package["manifest_path"].as_str().unwrap())
        .parent()
        .unwrap()
        .join("docs");

    let mut guides: Vec<PathBuf> = fs::read_dir(&docs)
        .unwrap_or_else(|error| panic!("{} should hold the guides: {error}", docs.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "md"))
        .collect();
    guides.sort();

    let mut code =
        format!("pub const LARAVEL_RUST_VERSION: &str = {version:?};\npub static GUIDES: &[(&str, &str)] = &[\n");
    for path in guides {
        let slug = path.file_stem().unwrap().to_str().unwrap();
        writeln!(code, "    ({slug:?}, include_str!({:?})),", path.display().to_string()).unwrap();
    }
    code.push_str("];\n");

    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("laravel_docs.rs"), code).unwrap();
}
