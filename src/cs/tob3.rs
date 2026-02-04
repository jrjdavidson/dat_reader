use campbell_fp2::Fp2;
use chrono::Datelike;
use numfmt::{Formatter, Precision};
use std::collections::HashMap;
use std::convert::TryInto;
use std::error::Error;
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

// ---------------------- Field Types ----------------------

#[derive(Debug, Clone)]
enum FieldType {
    Fp2,
    Ieee4,
    ULong,
    Long,
    SecNano,
    Ascii(usize),
    Unknown(String),
}

fn parse_field_type(s: &str) -> FieldType {
    let t = s.trim();

    if t.to_ascii_uppercase().starts_with("ASCII") {
        // allow "ASCII (32)" or "ASCII(32)"
        let digits: String = t.chars().filter(|c| c.is_ascii_digit()).collect();
        if let Ok(n) = digits.parse::<usize>() {
            return FieldType::Ascii(n);
        }
        return FieldType::Unknown(t.to_string());
    }

    match t {
        "FP2" => FieldType::Fp2,
        "IEEE4" => FieldType::Ieee4,
        "ULONG" => FieldType::ULong,
        "LONG" => FieldType::Long,
        "SecNano" => FieldType::SecNano,
        other => FieldType::Unknown(other.to_string()),
    }
}

fn field_size(ft: &FieldType) -> usize {
    match ft {
        FieldType::Fp2 => 2,
        FieldType::Ieee4 => 4,
        FieldType::ULong => 4,
        FieldType::Long => 4,
        FieldType::SecNano => 8,
        FieldType::Ascii(n) => *n,
        FieldType::Unknown(_) => 0,
    }
}

fn fmt_fp(val: f32, sig: u8) -> String {
    if val.is_nan() {
        "NaN".to_string()
    } else {
        let mut f = Formatter::new();
        f = f.precision(Precision::Significance(sig.into()));
        f.fmt2(val as f64).to_string()
    }
}

fn decode_record(
    rec_bytes: &[u8],
    field_types: &[FieldType],
) -> Result<Vec<String>, Box<dyn Error>> {
    let mut out = Vec::with_capacity(field_types.len());
    let mut off = 0usize;

    for ft in field_types {
        let sz = field_size(ft);
        if sz == 0 {
            return Err(format!("Unknown/unsupported field type: {:?}", ft).into());
        }
        if off + sz > rec_bytes.len() {
            return Err(format!(
                "Record too short while decoding {:?}: need {} bytes at offset {}, have {}",
                ft,
                sz,
                off,
                rec_bytes.len()
            )
            .into());
        }

        let slice = &rec_bytes[off..off + sz];

        let s = match ft {
            FieldType::Fp2 => Fp2::try_from(slice)?.to_string(),

            // Default IEEE4 to little-endian (adjust later if you find a file that needs BE)
            FieldType::Ieee4 => {
                let v = f32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]);
                fmt_fp(v, 6)
            }

            FieldType::ULong => {
                u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]).to_string()
            }
            FieldType::Long => {
                i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]).to_string()
            }

            // Placeholder representation: "secs.nanos"
            FieldType::SecNano => {
                let secs = u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]);
                let nanos = u32::from_le_bytes([slice[4], slice[5], slice[6], slice[7]]);
                format!("{}.{}", secs, format!("{:09}", nanos))
            }

            FieldType::Ascii(_) => String::from_utf8_lossy(slice)
                .trim_matches(char::from(0))
                .trim()
                .to_string(),

            FieldType::Unknown(t) => return Err(format!("Unknown field type {t}").into()),
        };

        out.push(s);
        off += sz;
    }

    Ok(out)
}

fn csv_escape(s: &str) -> String {
    // Minimal CSV escaping: quote if contains comma, quote, or newline; double inner quotes.
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

// ---------------------- Header & File Parsing ----------------------

#[derive(Debug, Clone)]
struct Tob3Header {
    // Full column list for this file: RECORD, TIMESTAMP, then data headers
    // columns: Vec<String>,
    // Data headers only (columns[2..]) used for schema union mapping
    data_headers: Vec<String>,
    // Field types aligned to data_headers
    field_types: Vec<FieldType>,

    // Meta needed for frame decoding
    frame_size: usize,
    record_size: usize,
    validation_stamp: u16,
    validation_alt: u16,
    subrec_step: f64,
    subrec_scale: f64,
}

fn read_tob3_header(reader: &mut BufReader<File>) -> Result<Tob3Header, Box<dyn Error>> {
    // Read first 6 header lines
    let mut header_lines = vec![];
    for _ in 0..6 {
        let mut buf = Vec::new();
        let bytes_read = reader.read_until(b'\n', &mut buf)?;
        if bytes_read == 0 {
            break;
        }
        header_lines.push(String::from_utf8_lossy(&buf).trim_end().to_string());
    }

    if header_lines.len() < 6 {
        return Err(format!("Not enough header lines (got {})", header_lines.len()).into());
    }

    let names_raw: Vec<String> = header_lines[2]
        .split(',')
        .map(|s| s.trim_matches('"').trim().to_string())
        .collect();

    let units_raw: Vec<String> = header_lines[3]
        .split(',')
        .map(|s| s.trim_matches('"').trim().to_string())
        .collect();

    let types_raw: Vec<String> = header_lines[5]
        .split(',')
        .map(|s| s.trim_matches('"').trim().to_string())
        .collect();

    let field_types_all: Vec<FieldType> = types_raw.iter().map(|t| parse_field_type(t)).collect();

    // Align lengths; decode only as many fields as we have name/unit/type for
    let n_fields = names_raw
        .len()
        .min(units_raw.len())
        .min(field_types_all.len());

    if n_fields == 0 {
        return Err("No fields found in header".into());
    }

    let names = &names_raw[..n_fields];
    let units = &units_raw[..n_fields];
    let field_types = field_types_all[..n_fields].to_vec();

    // Build data headers used for schema matching
    let data_headers: Vec<String> = names
        .iter()
        .zip(units.iter())
        .map(|(n, u)| format!("{} ({})", n, u))
        .collect();

    let mut columns = Vec::with_capacity(2 + data_headers.len());
    columns.push("RECORD".to_string());
    columns.push("TIMESTAMP".to_string());
    columns.extend(data_headers.iter().cloned());

    // Parse meta line
    let meta: Vec<String> = header_lines[1]
        .split(',')
        .map(|s| s.trim_matches('"').trim().to_string())
        .collect();

    let interval_field = meta.get(1).cloned().unwrap_or_default();
    let frame_size: usize = meta.get(2).and_then(|s| s.parse().ok()).unwrap_or(1024);
    let validation_stamp: u16 = meta.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
    let validation_alt = 0xFFFFu16.wrapping_sub(validation_stamp);

    // Interval parsing
    let (frame_interval, mut frame_multiplier) = if let Some(space_idx) = interval_field.find(' ') {
        let (ival, mult) = interval_field.split_at(space_idx);
        (
            ival.trim().parse::<f64>().unwrap_or(1.0),
            mult.trim().to_string(),
        )
    } else {
        (1.0, "SEC".to_string())
    };

    // Handle scaling prefix (USec, MSec etc.)
    let mut prescale = 1.0;
    if frame_multiplier.len() > 3
        && frame_multiplier
            .chars()
            .next()
            .unwrap_or('S')
            .is_alphabetic()
    {
        let prefix = frame_multiplier.chars().next().unwrap();
        match prefix {
            'U' => prescale = 1_000_000.0,
            'M' => prescale = 1_000.0,
            _ => {}
        }
        frame_multiplier = frame_multiplier[1..].to_string();
    }

    let time_abbr = match frame_multiplier.to_uppercase().as_str() {
        "SEC" => 1.0,
        "MIN" => 60.0,
        _ => 1.0,
    };

    let multiplier = prescale / time_abbr;
    let subrec_step = frame_interval / multiplier;

    // Frame time resolution -> subrec_scale
    let frametimeresolution = meta.get(5).cloned().unwrap_or_default();
    let scale = frametimeresolution
        .get(3..)
        .unwrap_or("")
        .trim_end_matches("sec")
        .to_string();
    let nscale: f64 = scale[..scale.len().saturating_sub(1)]
        .parse()
        .unwrap_or(1.0);
    let scalefac = if let Some(last) = scale.chars().last() {
        match last {
            'U' => 1_000_000.0,
            'M' => 1_000.0,
            _ if last.is_alphabetic() => 1.0,
            _ => 1.0,
        }
    } else {
        1.0
    };
    let subrec_scale = nscale / scalefac;

    // Record size is sum of field sizes
    let record_size: usize = field_types.iter().map(field_size).sum();
    if record_size == 0 {
        return Err("Computed record_size is 0; unsupported field types?".into());
    }

    Ok(Tob3Header {
        // columns,
        data_headers,
        field_types,
        frame_size,
        record_size,
        validation_stamp,
        validation_alt,
        subrec_step,
        subrec_scale,
    })
}

/// Parse a single file fully.
/// Returns header + records where each record has values aligned to header.data_headers.
fn parse_one_file(
    input_path: &Path,
) -> Result<(Tob3Header, Vec<(u32, chrono::NaiveDateTime, Vec<String>)>), Box<dyn Error>> {
    let file = File::open(input_path)?;
    let mut reader = BufReader::new(file);

    let hdr = read_tob3_header(&mut reader)?;

    // Read binary remainder
    let mut bin_data = Vec::new();
    reader.read_to_end(&mut bin_data)?;

    // Frame constants
    const FRAME_HEADER_SIZE: usize = 12;
    const FRAME_FOOTER_SIZE: usize = 4;

    let base = chrono::NaiveDate::from_ymd_opt(1990, 1, 1)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap();

    let mut records: Vec<(u32, chrono::NaiveDateTime, Vec<String>)> = Vec::new();
    let mut offset = 0usize;

    while offset + hdr.frame_size <= bin_data.len() {
        let frame = &bin_data[offset..offset + hdr.frame_size];

        // Footer validation
        let footer = &frame[hdr.frame_size - FRAME_FOOTER_SIZE..];
        let val1 = u16::from_le_bytes([footer[0], footer[1]]);
        let val2 = u16::from_le_bytes([footer[2], footer[3]]);
        if val2 != hdr.validation_stamp && val2 != hdr.validation_alt {
            offset += hdr.frame_size;
            continue;
        }

        // Frame header: timestamp + recnum
        let frame_ts = u64::from_le_bytes(frame[0..8].try_into().unwrap_or([0u8; 8]));
        let recnum_start = u32::from_le_bytes(frame[8..12].try_into().unwrap_or([0u8; 4]));

        // Plausibility check
        let plausible_dt = base.checked_add_signed(chrono::Duration::seconds(frame_ts as i64));
        if plausible_dt.is_none()
            || plausible_dt.unwrap().year() < 2000
            || plausible_dt.unwrap().year() > 2100
        {
            offset += hdr.frame_size;
            continue;
        }

        let data_area = &frame[FRAME_HEADER_SIZE..hdr.frame_size - FRAME_FOOTER_SIZE];
        let n_rec_frame = data_area.len() / hdr.record_size;

        if val1 == 0 {
            // Major frame
            for rec_idx in 0..n_rec_frame {
                let start = rec_idx * hdr.record_size;
                let end = start + hdr.record_size;
                let rec_bytes = &data_area[start..end];

                let vals = decode_record(rec_bytes, &hdr.field_types)?;

                let rec_ts =
                    frame_ts as f64 + (rec_idx as f64) * hdr.subrec_step + hdr.subrec_scale * 0.0;
                let seconds = rec_ts.trunc() as i64;
                let microseconds = ((rec_ts.fract()) * 1_000_000.0) as i64;

                let dt = base
                    + chrono::Duration::seconds(seconds)
                    + chrono::Duration::microseconds(microseconds);

                records.push((recnum_start + rec_idx as u32, dt, vals));
            }
        } else {
            // Minor frame: keep your boundary detection
            let mut temprec: Vec<(u32, chrono::NaiveDateTime, Vec<String>)> = Vec::new();
            let mut found_boundary = false;

            for rec_idx in 0..n_rec_frame {
                let start = rec_idx * hdr.record_size;
                let end = start + hdr.record_size;
                let rec_bytes = &data_area[start..end];

                let vals = decode_record(rec_bytes, &hdr.field_types)?;

                let rec_ts =
                    frame_ts as f64 + (rec_idx as f64) * hdr.subrec_step + hdr.subrec_scale * 0.0;
                let seconds = rec_ts.trunc() as i64;
                let microseconds = ((rec_ts.fract()) * 1_000_000.0) as i64;

                let dt = base
                    + chrono::Duration::seconds(seconds)
                    + chrono::Duration::microseconds(microseconds);

                temprec.push((recnum_start + rec_idx as u32, dt, vals));

                // embedded footer after each record
                let next_footer_start = FRAME_HEADER_SIZE + (rec_idx + 1) * hdr.record_size;
                if next_footer_start + FRAME_FOOTER_SIZE <= hdr.frame_size {
                    let next_footer =
                        &frame[next_footer_start..next_footer_start + FRAME_FOOTER_SIZE];
                    let next_val1 = u16::from_le_bytes([next_footer[0], next_footer[1]]);
                    let next_val2 = u16::from_le_bytes([next_footer[2], next_footer[3]]);

                    if next_val2 == hdr.validation_stamp || next_val2 == hdr.validation_alt {
                        let sizeoffset = next_val1 & 0x03FF;
                        let minor_bytes = sizeoffset as isize
                            - FRAME_FOOTER_SIZE as isize
                            - FRAME_HEADER_SIZE as isize;
                        let n_minor_rec = if hdr.record_size > 0 && minor_bytes > 0 {
                            (minor_bytes as usize) / hdr.record_size
                        } else {
                            0
                        };
                        if n_minor_rec == rec_idx + 1 {
                            found_boundary = true;
                            records.extend(temprec.drain(..));
                            break;
                        }
                    }
                }
            }

            if !found_boundary {
                records.extend(temprec);
            }
        }

        offset += hdr.frame_size;
    }

    // Keep per-file ordering stable (record number)
    records.sort_by_key(|r| r.0);

    Ok((hdr, records))
}

// ---------------------- Multi-schema join (paths array) ----------------------

/// Build a global union header from a list of file paths.
/// Matching is done by exact `data_headers` string (e.g. "AirTC_lower (Deg C)").
fn build_global_header_from_paths(
    paths: &[PathBuf],
) -> Result<(Vec<String>, HashMap<String, usize>), Box<dyn Error>> {
    let mut global_cols: Vec<String> = vec!["RECORD".into(), "TIMESTAMP".into()];
    let mut data_index: HashMap<String, usize> = HashMap::new();

    for path in paths {
        let file = File::open(path)?;
        let mut reader = BufReader::new(file);
        let hdr = read_tob3_header(&mut reader)?;

        for dh in &hdr.data_headers {
            if !data_index.contains_key(dh) {
                let idx = global_cols.len() - 2; // data section index
                data_index.insert(dh.clone(), idx);
                global_cols.push(dh.clone());
            }
        }
    }

    Ok((global_cols, data_index))
}

/// Public API: parse multiple files (possibly different schemas) into a single CSV.
/// - `input_paths`: slice of file paths (PathBuf, &Path, &str all fine via AsRef<Path>)
/// - `output_csv`: output filename
///
/// Output columns are the union of all schemas; matching by identical header text.
/// Rows are written streaming in input path order (sorted for deterministic output).
pub fn parse_tob3_many<P: AsRef<Path>>(
    input_paths: &[P],
    output_csv: &str,
) -> Result<(), Box<dyn Error>> {
    if input_paths.is_empty() {
        return Err("No input paths provided".into());
    }

    // Normalise to PathBuf and sort for deterministic output
    let mut paths: Vec<PathBuf> = input_paths
        .iter()
        .map(|p| p.as_ref().to_path_buf())
        .collect();
    paths.sort();

    // Pass 1: union header
    let (global_cols, global_map) = build_global_header_from_paths(&paths)?;
    let global_data_len = global_cols.len() - 2;

    // Open output and write header
    let mut writer = BufWriter::new(File::create(output_csv)?);
    writer.write_all(
        global_cols
            .iter()
            .map(|c| csv_escape(c))
            .collect::<Vec<_>>()
            .join(",")
            .as_bytes(),
    )?;
    writer.write_all(b"\n")?;

    // Pass 2: parse and align each file into global schema
    for path in &paths {
        let (hdr, records) = parse_one_file(path)?;

        // Map this file’s data columns to global indices
        let file_to_global: Vec<usize> = hdr
            .data_headers
            .iter()
            .map(|h| {
                *global_map
                    .get(h)
                    .expect("global header should include this")
            })
            .collect();

        for (recnum, dt, vals) in records {
            let mut row_vals = vec![String::new(); global_data_len];

            for (i, v) in vals.into_iter().enumerate() {
                if let Some(&gidx) = file_to_global.get(i) {
                    if gidx < row_vals.len() {
                        row_vals[gidx] = csv_escape(&v);
                    }
                }
            }

            let mut row = Vec::with_capacity(2 + row_vals.len());
            row.push(recnum.to_string());
            row.push(dt.to_string());
            row.extend(row_vals);

            writer.write_all(row.join(",").as_bytes())?;
            writer.write_all(b"\n")?;
        }
    }

    Ok(())
}

/// Currently just treats input as a single file path.
#[allow(dead_code)]
pub fn parse_tob3(input_path: &str, output_path: &str) -> Result<(), Box<dyn Error>> {
    parse_tob3_many(&[input_path], output_path)
}
#[cfg(test)]
mod tests {
    use crate::cs::parse_many;
    use std::fs;
    use std::path::Path;

    #[test]
    fn test_parse_many_tob3() {
        let input_paths = &["tests/ten_second2532.dat"];
        let output_path = "tests/output_test.csv";

        let result = parse_many(input_paths, output_path);
        assert!(result.is_ok(), "parse_many failed: {:?}", result);

        assert!(Path::new(output_path).exists(), "Output file not created");
        let output = fs::read_to_string(output_path).expect("Failed to read output file");
        assert!(!output.is_empty(), "Output file is empty");

        let _ = fs::remove_file(output_path);
    }

    #[test]
    fn tob3_header_requires_six_lines() {
        use std::fs::File;
        use std::io::{BufReader, Write};

        let mut p = std::env::temp_dir();
        p.push("dr_tob3_short_header.dat");

        {
            let mut f = File::create(&p).unwrap();
            writeln!(f, "\"TOB3\",\"x\"").unwrap();
            writeln!(f, "\"meta\"").unwrap();
            // only 2 lines; should fail
        }

        let file = File::open(&p).unwrap();
        let mut reader = BufReader::new(file);
        let err = super::read_tob3_header(&mut reader)
            .err()
            .expect("expected error");
        assert!(err
            .to_string()
            .to_ascii_lowercase()
            .contains("not enough header lines"));

        let _ = std::fs::remove_file(&p);
    }
}
