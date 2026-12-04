use flate2::{write::DeflateEncoder, Compression};
use std::{
    env,
    fs::{self, File},
    io::Write,
    path::Path,
};

const VOCAB_JSON_FILES: &[&str] = &[
    "word-dictionary.json",
    "lemmas-en.json",
    "word-levels.json",
    "reader-vocabulary.json",
    "starter-glosses.json",
];

fn main() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR must be set");
    let out_dir = env::var("OUT_DIR").expect("OUT_DIR must be set");
    let data_dir = Path::new(&manifest_dir).join("src/vocab/data");
    let out_path = Path::new(&out_dir);

    println!("cargo:rerun-if-changed=build.rs");
    for file_name in VOCAB_JSON_FILES {
        let src = data_dir.join(file_name);
        println!("cargo:rerun-if-changed={}", src.display());
        let raw = fs::read(&src).unwrap_or_else(|e| {
            panic!("failed to read {}: {e}", src.display());
        });
        let dst = out_path.join(format!("{file_name}.deflate"));
        let file = File::create(&dst).unwrap_or_else(|e| {
            panic!("failed to create {}: {e}", dst.display());
        });
        let mut encoder = DeflateEncoder::new(file, Compression::best());
        encoder.write_all(&raw).unwrap_or_else(|e| {
            panic!("failed to compress {}: {e}", src.display());
        });
        encoder.finish().unwrap_or_else(|e| {
            panic!("failed to finalize {}: {e}", dst.display());
        });
    }
}
