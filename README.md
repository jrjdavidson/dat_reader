
# dat_reader

A Rust library and CLI tool for reading Campbell Scientific data files (TOB3 only so far) and converting them to CSV. Inspired by publicly available format descriptions and open-source utilities.

## Features
- TOB3 binary format parsing
- File type detection (TOB3/TOB1/TOA5/CSIXML)
- Union schema merging across multiple input files
- Deterministic output regardless of input order

## Usage
```
cargo run -- <input1.dat> <input2.dat> -o output.csv
```

- **TOB3** (binary table data) parsing to CSV
- **File type detection + dispatch scaffold** (TOB3/TOB1/TOA5/CSIXML detection; TOB3 parsing implemented)
- **Union schema output** across multiple input files (columns are matched by exact header text, and the output header is the union of all columns)
- **Deterministic output** (input paths are sorted before processing)

🚧 Planned:
- TOB1 parser module
- TOA5 parser module
- Mixed-type merging (TOB3 + TOA5 + TOB1 into a single normalized output)

---

## Why?

Campbell Scientific loggers often produce data files in formats like **TOB3** (binary), which can be inconvenient to work with directly. `dat_reader` converts these files into CSV for analysis or ingest into downstream pipelines.

---

## Supported Formats

| Format | Status | Notes |
|-------:|:------:|------|
| TOB3   | ✅      | Binary frames with header metadata |
| TOB1   | 🚧      | Detected, not implemented yet |
| TOA5   | 🚧      | Detected, not implemented yet |
| CSIXML | 🚧      | Detected, not implemented yet |

At the moment, **mixed-type inputs are rejected**.
---

## License
MIT

## Acknowledgements
This project was inspired by the ideas and file-format exploration found in:

https://github.com/spirrobe/campbell (Python utilities for Campbell formats)
