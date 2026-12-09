//! Build script: generate Vietnamese dictionary data at compile time.
//!
//! Produces three artifacts in OUT_DIR:
//! - `viet_syllables.rs`: phf::Set<&'static str> for TuDien.dic (~7K syllables, O(1))
//! - `double_consonant_words.rs`: phf::Set<&'static str> for double_consonant_words.txt (O(1))
//! - `keep_english.rs`: phf::Set<&'static str> for keep_english.dic (O(1))

use std::env;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;

fn main() {
    let out_dir = env::var("OUT_DIR").expect("OUT_DIR must be set by Cargo");
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR must be set");

    let tu_dien_path = Path::new(&manifest_dir).join("data/TuDien.dic");
    let double_consonant_path =
        Path::new(&manifest_dir).join("src/data/double_consonant_words.txt");
    let keep_english_path = Path::new(&manifest_dir).join("data/keep_english.dic");

    // Tell Cargo to re-run if dictionary files change
    println!("cargo:rerun-if-changed=data/TuDien.dic");
    println!("cargo:rerun-if-changed=src/data/double_consonant_words.txt");
    println!("cargo:rerun-if-changed=data/keep_english.dic");

    generate_viet_syllables(&tu_dien_path, &out_dir);
    generate_double_consonant_words(&double_consonant_path, &out_dir);
    generate_keep_english(&keep_english_path, &out_dir);
}

/// Generate phf::Set<&'static str> for single-syllable Vietnamese words.
/// Output: OUT_DIR/viet_syllables.rs
fn generate_viet_syllables(path: &Path, out_dir: &str) {
    let file = File::open(path).expect("Cannot open TuDien.txt");
    let reader = BufReader::new(file);

    let mut entries: Vec<String> = Vec::new();
    for line in reader.lines() {
        let line = line.expect("Failed to read TuDien.txt line");
        let entry = line.trim().to_string();
        if !entry.is_empty() {
            entries.push(entry);
        }
    }

    let out_path = Path::new(out_dir).join("viet_syllables.rs");
    let mut out = File::create(&out_path).expect("Cannot create viet_syllables.rs");

    // Generate phf::Set using phf_codegen
    let mut set_builder = phf_codegen::Set::new();
    for entry in &entries {
        set_builder.entry(entry.as_str());
    }

    write!(
        out,
        "/// Vietnamese single-syllable dictionary (~{} entries).
/// Generated at build time from data/TuDien.txt.
/// O(1) lookup via perfect hash function.
static VIET_SYLLABLES: phf::Set<&'static str> = {};",
        entries.len(),
        set_builder.build()
    )
    .expect("Failed to write viet_syllables.rs");

    eprintln!(
        "cargo:warning=Generated VIET_SYLLABLES with {} entries",
        entries.len()
    );
}

/// Generate phf::Set<&'static str> for English words with Telex tone-marker double consonants.
/// Used for triple-tone auto-correction at SPACE boundary (e.g. "assset" → "asset").
/// Output: OUT_DIR/double_consonant_words.rs
fn generate_double_consonant_words(path: &Path, out_dir: &str) {
    let file = File::open(path).expect("Cannot open double_consonant_words.txt");
    let reader = BufReader::new(file);

    let mut entries: Vec<String> = Vec::new();
    for line in reader.lines() {
        let line = line.expect("Failed to read double_consonant_words.txt line");
        let entry = line.trim().to_string();
        if !entry.is_empty() {
            entries.push(entry);
        }
    }

    let out_path = Path::new(out_dir).join("double_consonant_words.rs");
    let mut out = File::create(&out_path).expect("Cannot create double_consonant_words.rs");

    let mut set_builder = phf_codegen::Set::new();
    for entry in &entries {
        set_builder.entry(entry.as_str());
    }

    write!(
        out,
        "/// English words containing Telex tone-marker double consonants (~{} entries).
/// Generated at build time from src/data/double_consonant_words.txt.
/// O(1) lookup via perfect hash function.
static DOUBLE_CONSONANT_WORDS: phf::Set<&'static str> = {};",
        entries.len(),
        set_builder.build()
    )
    .expect("Failed to write double_consonant_words.rs");

    eprintln!(
        "cargo:warning=Generated DOUBLE_CONSONANT_WORDS with {} entries",
        entries.len()
    );
}

/// Generate phf::Set<&'static str> for short English words corrupted by Telex/VNI.
/// Output: OUT_DIR/keep_english.rs
fn generate_keep_english(path: &Path, out_dir: &str) {
    let file = File::open(path).expect("Cannot open keep_english.dic");
    let reader = BufReader::new(file);
    // lint: `lines_filter_map_ok` demands `map_while(Result::ok)`, which would
    // STOP at the first Err and drop every subsequent word from the generated
    // dictionary (skip-and-continue frozen per review). All equivalent
    // rewrites (flatten / filter(is_ok)+unwrap / match-based filter_map) are
    // also rewritten to map_while by clippy, so keep the original
    // skip-and-continue form under a narrow line-level allow.
    #[allow(clippy::lines_filter_map_ok)]
    let words: Vec<String> = reader
        .lines()
        .filter_map(|l| l.ok())
        .map(|l| l.trim().to_lowercase())
        .filter(|l| !l.is_empty())
        .collect();

    let out_path = Path::new(out_dir).join("keep_english.rs");
    let mut out = File::create(&out_path).expect("Cannot create keep_english.rs");

    let mut set_builder = phf_codegen::Set::new();
    for w in &words {
        set_builder.entry(w.as_str());
    }

    write!(
        out,
        "/// Short English words that Telex/VNI tone modifiers corrupt (~{} entries).
/// Generated at build time from data/keep_english.dic.
/// O(1) lookup via perfect hash function.
static KEEP_ENGLISH: phf::Set<&'static str> = {};",
        words.len(),
        set_builder.build()
    )
    .expect("Failed to write keep_english.rs");

    eprintln!(
        "cargo:warning=Generated KEEP_ENGLISH with {} entries",
        words.len()
    );
}
