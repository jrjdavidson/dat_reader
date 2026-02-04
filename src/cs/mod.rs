// src/cs/mod.rs
pub mod detect;
pub mod tob3;

use detect::{detect_filetype, CsFileType};
use std::error::Error;
use std::path::{Path, PathBuf};

/// Parse multiple Campbell files into one CSV.
/// Current policy: **fail fast** if input contains mixed types.
/// Later: this can be upgraded to normalize-to-IR and merge across types.
pub fn parse_many<P: AsRef<Path>>(
    input_paths: &[P],
    output_csv: &str,
) -> Result<(), Box<dyn Error>> {
    if input_paths.is_empty() {
        return Err("No input paths provided".into());
    }

    let mut paths: Vec<PathBuf> = input_paths
        .iter()
        .map(|p| p.as_ref().to_path_buf())
        .collect();
    paths.sort();

    // Detect file types for all inputs
    let mut types_found: Vec<(PathBuf, CsFileType)> = Vec::with_capacity(paths.len());
    for p in &paths {
        let ft = detect_filetype(p)?;
        types_found.push((p.clone(), ft));
    }

    // Determine unique types (excluding Unknown? we treat Unknown as a type and fail)
    let mut unique: Vec<CsFileType> = Vec::new();
    for (_, ft) in &types_found {
        if !unique.contains(ft) {
            unique.push(ft.clone());
        }
    }

    // Fail fast on mixed types
    if unique.len() != 1 {
        let mut msg = String::from("Mixed/unsupported input types detected:\n");
        for (p, ft) in types_found {
            msg.push_str(&format!("  - {}: {:?}\n", p.display(), ft));
        }
        msg.push_str("Current policy: all inputs must be the same type (TOB3 only implemented).");
        return Err(msg.into());
    }

    // Dispatch
    match &unique[0] {
        CsFileType::Tob3 => tob3::parse_tob3_many(&paths, output_csv),
        CsFileType::Tob1 => Err("TOB1 detected but parser not implemented yet".into()),
        CsFileType::Toa5 => Err("TOA5 detected but parser not implemented yet".into()),
        CsFileType::Csixml => Err("CSIXML detected but parser not implemented yet".into()),
        CsFileType::Unknown(t) => Err(format!("Unknown/unsupported file type token: {t}").into()),
    }
}
