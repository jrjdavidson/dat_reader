fn main() {
    let input_paths = &["tests/ten_second2532.dat", "tests/ten_second2532 copy.dat"];
    let output_path = "ten_second.csv";

    if let Err(e) = dat_reader::parse_many(input_paths, output_path) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}
