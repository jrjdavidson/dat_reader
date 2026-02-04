use std::fs;
use std::path::Path;

#[test]
fn parse_many_tob3_creates_output() {
    let input_paths = &["tests/ten_second2532.dat"]; // real TOB3 sample
    let output_path = "tests/output_test.csv";

    let result = dat_reader::parse_many(input_paths, output_path);
    assert!(result.is_ok(), "parse_many failed: {result:?}");

    assert!(Path::new(output_path).exists(), "Output file not created");

    let output = fs::read_to_string(output_path).expect("Failed to read output file");
    assert!(!output.is_empty(), "Output file is empty");

    let _ = fs::remove_file(output_path);
}
