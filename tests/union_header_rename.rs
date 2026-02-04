use std::fs;

fn split_csv_simple(line: &str) -> Vec<String> {
    // Simple CSV splitter good enough for your current fixtures
    // (no commas inside quoted fields).
    line.split(',')
        .map(|s| s.trim().trim_matches('"').to_string())
        .collect()
}

#[test]
fn union_schema_handles_renamed_column_with_blanks() {
    let a = "tests/ten_second2532.dat";
    let b = "tests/ten_second2532 copy.dat";
    let out = "tests/out_union_rename.csv";

    dat_reader::parse_many(&[a, b], out).expect("parse_many should succeed");

    let text = fs::read_to_string(out).expect("output should be readable");
    let mut lines = text.lines();

    let header_line = lines.next().expect("expected header line");
    let headers = split_csv_simple(header_line);

    // Basic structure
    assert_eq!(headers.get(0).map(String::as_str), Some("RECORD"));
    assert_eq!(headers.get(1).map(String::as_str), Some("TIMESTAMP"));

    // Columns we care about
    let upess = "Air_Upess (hPa)";
    let press = "Air_press (hPa)";

    let idx_upess = headers
        .iter()
        .position(|h| h == upess)
        .expect("expected Air_Upess (hPa) in union header");
    let idx_press = headers
        .iter()
        .position(|h| h == press)
        .expect("expected Air_press (hPa) in union header");

    let mut saw_upess_only = false;
    let mut saw_press_only = false;

    for line in lines {
        if line.trim().is_empty() {
            continue;
        }

        let cols = split_csv_simple(line);

        // Ensure output rows are aligned with header width
        assert!(
            cols.len() >= headers.len(),
            "row has fewer columns than header: row_len={}, header_len={}\nrow={}",
            cols.len(),
            headers.len(),
            line
        );

        let v_upess = cols[idx_upess].trim();
        let v_press = cols[idx_press].trim();

        // In a renamed-column scenario, both should never be populated on the same row.
        assert!(
            !(!v_upess.is_empty() && !v_press.is_empty()),
            "unexpected: both Air_Upess and Air_press populated in same row:\n{}",
            line
        );

        if !v_upess.is_empty() && v_press.is_empty() {
            saw_upess_only = true;
        }
        if !v_press.is_empty() && v_upess.is_empty() {
            saw_press_only = true;
        }

        if saw_upess_only && saw_press_only {
            break;
        }
    }

    assert!(
        saw_upess_only,
        "expected at least one row with Air_Upess filled and Air_press blank"
    );
    assert!(
        saw_press_only,
        "expected at least one row with Air_press filled and Air_Upess blank"
    );

    let _ = fs::remove_file(out);
}

#[test]
fn output_is_deterministic_for_input_order() {
    let a = "tests/ten_second2532.dat";
    let b = "tests/ten_second2532 copy.dat";

    let out1 = "tests/out_det_1.csv";
    let out2 = "tests/out_det_2.csv";

    // Run in one order
    dat_reader::parse_many(&[a, b], out1).expect("parse_many should succeed");
    // Run in reverse order
    dat_reader::parse_many(&[b, a], out2).expect("parse_many should succeed");

    let s1 = fs::read_to_string(out1).expect("out1 readable");
    let s2 = fs::read_to_string(out2).expect("out2 readable");

    assert_eq!(
        s1, s2,
        "expected deterministic output regardless of input order"
    );

    let _ = fs::remove_file(out1);
    let _ = fs::remove_file(out2);
}
