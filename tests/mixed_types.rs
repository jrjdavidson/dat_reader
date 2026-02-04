use std::fs::File;
use std::io::Write;

#[test]
fn parse_many_fails_on_mixed_types() {
    // Create two tiny temp files with different first-line tokens
    let mut p1 = std::env::temp_dir();
    p1.push("mix_tob3.dat");
    let mut p2 = std::env::temp_dir();
    p2.push("mix_toa5.dat");

    {
        let mut f = File::create(&p1).unwrap();
        writeln!(f, "\"TOB3\",\"x\",\"y\"").unwrap();
        // minimal stub; parse will fail later, but we shouldn't get that far if mixed types
    }
    {
        let mut f = File::create(&p2).unwrap();
        writeln!(f, "\"TOA5\",\"x\",\"y\"").unwrap();
    }

    let inputs = &[p1.as_path(), p2.as_path()];
    let out = std::env::temp_dir().join("mix_out.csv");

    let err = dat_reader::parse_many(inputs, out.to_str().unwrap())
        .err()
        .expect("expected error");

    let msg = err.to_string();
    assert!(msg.contains("Mixed"), "unexpected error: {msg}");

    let _ = std::fs::remove_file(&p1);
    let _ = std::fs::remove_file(&p2);
    let _ = std::fs::remove_file(&out);
}
