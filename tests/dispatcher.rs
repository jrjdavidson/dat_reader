use std::fs::File;
use std::io::Write;

#[test]
fn dispatcher_rejects_unknown_type() {
    let mut p = std::env::temp_dir();
    p.push("dr_unknown_type.dat");

    {
        let mut f = File::create(&p).unwrap();
        writeln!(f, "\"NOT_A_TYPE\",\"x\",\"y\"").unwrap();
    }

    let out = std::env::temp_dir().join("dr_unknown_out.csv");

    let err = dat_reader::cs::parse_many(&[p.as_path()], out.to_str().unwrap())
        .err()
        .expect("expected failure");

    let msg = err.to_string();
    assert!(
        msg.to_ascii_lowercase().contains("unknown") || msg.contains("NOT_A_TYPE"),
        "{msg}"
    );

    let _ = std::fs::remove_file(&p);
    let _ = std::fs::remove_file(&out);
}

#[test]
fn dispatcher_reports_unimplemented_toa5() {
    let mut p = std::env::temp_dir();
    p.push("dr_toa5_only.dat");

    {
        let mut f = File::create(&p).unwrap();
        writeln!(f, "\"TOA5\",\"station\",\"CR1000\"").unwrap();
        writeln!(f, "\"TIMESTAMP\",\"RECORD\",\"x\"").unwrap();
        writeln!(f, "\"TS\",\"RN\",\"\"").unwrap();
        writeln!(f, "\"\",\"\",\"Smp\"").unwrap();
        writeln!(f, "\"\",\"\",\"FP2\"").unwrap();
        writeln!(f, "2020-01-01 00:00:00,0,1.23").unwrap();
    }

    let out = std::env::temp_dir().join("dr_toa5_out.csv");

    let err = dat_reader::cs::parse_many(&[p.as_path()], out.to_str().unwrap())
        .err()
        .expect("expected failure");

    assert!(err
        .to_string()
        .to_ascii_lowercase()
        .contains("not implemented"));

    let _ = std::fs::remove_file(&p);
    let _ = std::fs::remove_file(&out);
}
