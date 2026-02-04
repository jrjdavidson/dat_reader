// src/cs/detect.rs
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CsFileType {
    Tob3,
    Tob1,
    Toa5,
    Csixml,
    Unknown(String),
}

/// Detect Campbell file type by sniffing the first line.
/// Inspired by the Python repo's approach: read the first line, split by comma,
/// strip quotes, and use token[0] as the file type. [1](https://github.com/spirrobe/campbell/blob/master/read_cs_files.py)
pub fn detect_filetype(path: &Path) -> Result<CsFileType, std::io::Error> {
    let file = File::open(path)?;
    let mut reader = BufReader::new(file);

    let mut buf = Vec::<u8>::new();
    let n = reader.read_until(b'\n', &mut buf)?;
    if n == 0 {
        return Ok(CsFileType::Unknown("empty file".into()));
    }

    let line = String::from_utf8_lossy(&buf);
    let trimmed = line.trim_start();

    // Quick XML sniff. We are not implementing CSIXML parsing now.
    if trimmed.starts_with("<?xml") {
        return Ok(CsFileType::Csixml);
    }

    // First CSV-ish token is the filetype, typically quoted.
    let token0 = trimmed
        .split(',')
        .next()
        .unwrap_or("")
        .trim()
        .trim_matches('"')
        .to_ascii_uppercase();

    let ft = match token0.as_str() {
        "TOB3" => CsFileType::Tob3,
        "TOB1" => CsFileType::Tob1,
        "TOA5" => CsFileType::Toa5,
        "CSIXML" => CsFileType::Csixml,
        other if other.is_empty() => CsFileType::Unknown("missing filetype token".into()),
        other => CsFileType::Unknown(other.to_string()),
    };

    Ok(ft)
}
#[cfg(test)]
mod tests {
    use super::{detect_filetype, CsFileType};
    use std::fs::File;
    use std::io::Write;

    fn write_temp(name: &str, content: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(name);
        let mut f = File::create(&p).unwrap();
        write!(f, "{content}").unwrap();
        p
    }

    #[test]
    fn detect_tob3_quoted() {
        let p = write_temp("dr_detect_tob3_quoted.dat", "\"TOB3\",\"x\",\"y\"\n");
        let ft = detect_filetype(&p).unwrap();
        assert_eq!(ft, CsFileType::Tob3);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn detect_toa5_unquoted_and_lowercase() {
        let p = write_temp("dr_detect_toa5_lower.dat", "toa5,x,y\n");
        let ft = detect_filetype(&p).unwrap();
        assert_eq!(ft, CsFileType::Toa5);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn detect_tob1_with_whitespace() {
        let p = write_temp("dr_detect_tob1_ws.dat", "   \"TOB1\" , \"x\" \n");
        let ft = detect_filetype(&p).unwrap();
        assert_eq!(ft, CsFileType::Tob1);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn detect_xml_prolog() {
        let p = write_temp(
            "dr_detect_xml.dat",
            "<?xml version=\"1.0\"?>\n<csixml version=\"1.0\"></csixml>",
        );
        let ft = detect_filetype(&p).unwrap();
        assert_eq!(ft, CsFileType::Csixml);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn detect_empty_file() {
        let p = write_temp("dr_detect_empty.dat", "");
        let ft = detect_filetype(&p).unwrap();
        matches!(ft, CsFileType::Unknown(_));
        let _ = std::fs::remove_file(p);
    }
}
