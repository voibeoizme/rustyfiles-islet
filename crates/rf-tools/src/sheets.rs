//! Spreadsheets put together (pure Rust: calamine reads xlsx, xlsm, xlsb, xls and ods; CSV is read here; rust_xlsxwriter writes the
//! result), so Excel does not have to be open.
//!
//! - [`Merge::Append`]: the rows of every sheet one under another in one sheet. Columns are matched by their heading (the first row
//!   that has anything in it), whatever their order in each file; a heading one file lacks stays empty in its rows. A first column
//!   can say which file (and sheet) each row came from.
//! - [`Merge::Sheets`]: every sheet of every file as a sheet of its own in one workbook, named after its file.

use std::path::{Path, PathBuf};

use calamine::{Data, Reader};
use rust_xlsxwriter::{Format, Workbook};

use crate::{Progress, ToolError};

/// How [`merge`] puts the sheets together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Merge {
    /// One sheet; `source`: the heading of a first column naming where each row came from (none: no such column).
    Append { source: Option<String> },
    /// One sheet each.
    Sheets,
}

/// A sheet read: its name and its rows (cells as read; trailing empty rows dropped).
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<Data>>,
}

/// Every sheet of a workbook, or the one of a CSV file.
pub fn read(path: &Path) -> Result<Vec<Sheet>, ToolError> {
    let bad = |e: String| ToolError::Unreadable(path.to_path_buf(), e);
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext == "csv" || ext == "tsv" || ext == "txt" {
        let bytes = std::fs::read(path).map_err(|e| bad(e.to_string()))?;
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        return Ok(vec![Sheet { name, rows: parse_csv(&decode(&bytes)).into_iter().map(|r| r.into_iter().map(cell_of_text).collect()).collect() }]);
    }
    let mut book = calamine::open_workbook_auto(path).map_err(|e| match e.to_string() {
        s if s.to_ascii_lowercase().contains("password") || s.to_ascii_lowercase().contains("encrypt") => ToolError::Password(path.to_path_buf()),
        s => bad(s),
    })?;
    let mut out = Vec::new();
    for name in book.sheet_names() {
        let range = book.worksheet_range(&name).map_err(|e| bad(e.to_string()))?;
        let mut rows: Vec<Vec<Data>> = range.rows().map(|r| r.to_vec()).collect();
        while rows.last().is_some_and(|r| r.iter().all(|c| *c == Data::Empty)) {
            rows.pop();
        }
        out.push(Sheet { name, rows });
    }
    Ok(out)
}

/// Text of a file as people save CSV: UTF-8 (with or without its mark), UTF-16 with its mark, else Windows' Western code page.
fn decode(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&units);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&units);
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        // Windows-1252 for the bytes that are not UTF-8 (Latin-1 is its near match and needs no table)
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

/// Reads CSV: the separator is the one of `,` `;` and tab that the first line has most of; quotes as RFC 4180 has them.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let first = text.lines().next().unwrap_or("");
    let sep = [',', ';', '\t'].into_iter().max_by_key(|c| first.matches(*c).count()).filter(|c| first.contains(*c)).unwrap_or(',');
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cell.push('"');
                } else {
                    quoted = false;
                }
            } else {
                cell.push(c);
            }
        } else if c == '"' && cell.is_empty() {
            quoted = true;
        } else if c == sep {
            row.push(std::mem::take(&mut cell));
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut cell));
            rows.push(std::mem::take(&mut row));
        } else {
            cell.push(c);
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    while rows.last().is_some_and(|r| r.iter().all(|c| c.is_empty())) {
        rows.pop();
    }
    rows
}

/// A CSV cell: a number when it reads as one (not when it has leading zeros, as a phone number or a code does).
fn cell_of_text(s: String) -> Data {
    let t = s.trim();
    if t.is_empty() {
        return Data::Empty;
    }
    let leading_zero = t.len() > 1 && t.starts_with('0') && !t.starts_with("0.");
    if !leading_zero && t.chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | '.' | 'e' | 'E' | '+')) {
        if let Ok(i) = t.parse::<i64>() {
            return Data::Int(i);
        }
        if let Ok(f) = t.parse::<f64>() {
            if f.is_finite() {
                return Data::Float(f);
            }
        }
    }
    Data::String(s)
}

/// A heading as it is matched with the others (case and spaces aside).
fn key(cell: &Data) -> String {
    text_of(cell).split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn text_of(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) | Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => f.to_string(),
        Data::Bool(b) => b.to_string(),
        Data::DateTime(d) => d.as_f64().to_string(),
        Data::Error(e) => e.to_string(),
    }
}

/// The rows of `sheets` (name of where they came from, sheet) one under another: the headings, then the rows.
pub fn append(sheets: &[(String, &Sheet)], source: bool) -> (Vec<Data>, Vec<Vec<Data>>) {
    let mut heads: Vec<Data> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    let mut rows = Vec::new();
    for (from, sheet) in sheets {
        let Some(at) = sheet.rows.iter().position(|r| r.iter().any(|c| *c != Data::Empty)) else { continue };
        // where each of this sheet's columns goes
        let mut place = Vec::new();
        for (i, h) in sheet.rows[at].iter().enumerate() {
            let k = if *h == Data::Empty { format!("\u{0}{i}") } else { key(h) };
            let col = match keys.iter().position(|x| *x == k) {
                Some(c) => c,
                None => {
                    keys.push(k);
                    heads.push(h.clone());
                    keys.len() - 1
                }
            };
            place.push(col);
        }
        for r in &sheet.rows[at + 1..] {
            if r.iter().all(|c| *c == Data::Empty) {
                continue;
            }
            let mut out = vec![Data::Empty; keys.len()];
            for (i, c) in r.iter().enumerate() {
                match place.get(i) {
                    Some(&col) => out[col] = c.clone(),
                    // a cell past the headings: a column of its own with no heading
                    None => {
                        keys.push(format!("\u{0}{}-{i}", keys.len()));
                        heads.push(Data::Empty);
                        place.push(keys.len() - 1);
                        out.push(c.clone());
                    }
                }
            }
            if source {
                out.insert(0, Data::String(from.clone()));
            }
            rows.push(out);
        }
    }
    (heads, rows)
}

/// A sheet name Excel takes: at most 31 characters, none of `[]:*?/\`, not used yet.
pub fn sheet_name(want: &str, used: &[String]) -> String {
    let clean: String = want.chars().filter(|c| !"[]:*?/\\".contains(*c)).collect::<String>().trim_matches('\'').trim().to_string();
    let clean = if clean.is_empty() { "Sheet".to_string() } else { clean };
    for n in 1.. {
        let tail = if n == 1 { String::new() } else { format!(" ({n})") };
        let room = 31 - tail.chars().count();
        let name: String = clean.chars().take(room).collect::<String>() + &tail;
        if !used.iter().any(|u| u.eq_ignore_ascii_case(&name)) {
            return name;
        }
    }
    unreachable!()
}

struct Writer {
    date: Format,
    date_time: Format,
    time: Format,
    bold: Format,
}

impl Writer {
    fn new() -> Writer {
        Writer {
            date: Format::new().set_num_format("yyyy-mm-dd"),
            date_time: Format::new().set_num_format("yyyy-mm-dd hh:mm"),
            time: Format::new().set_num_format("hh:mm:ss"),
            bold: Format::new().set_bold(),
        }
    }

    fn cell(&self, ws: &mut rust_xlsxwriter::Worksheet, row: u32, col: u16, c: &Data, head: bool) -> Result<(), rust_xlsxwriter::XlsxError> {
        match c {
            Data::Empty => {}
            Data::Int(i) => {
                ws.write_number(row, col, *i as f64)?;
            }
            Data::Float(f) => {
                ws.write_number(row, col, *f)?;
            }
            Data::Bool(b) => {
                ws.write_boolean(row, col, *b)?;
            }
            Data::DateTime(d) => {
                let v = d.as_f64();
                let fmt = if v < 1.0 {
                    &self.time
                } else if v.fract().abs() > 1e-9 {
                    &self.date_time
                } else {
                    &self.date
                };
                ws.write_number_with_format(row, col, v, fmt)?;
            }
            other => {
                let s: String = text_of(other).chars().take(32_000).collect();
                if head {
                    ws.write_string_with_format(row, col, &s, &self.bold)?;
                } else {
                    ws.write_string(row, col, &s)?;
                }
            }
        }
        Ok(())
    }

    fn rows(&self, ws: &mut rust_xlsxwriter::Worksheet, rows: &[Vec<Data>], heads: bool) -> Result<(), rust_xlsxwriter::XlsxError> {
        for (r, row) in rows.iter().enumerate().take(1_048_576) {
            for (c, cell) in row.iter().enumerate().take(16_384) {
                self.cell(ws, r as u32, c as u16, cell, heads && r == 0)?;
            }
        }
        Ok(())
    }
}

/// The spreadsheets put together into `out` (.xlsx).
pub fn merge(files: &[PathBuf], how: &Merge, out: &Path, p: &Progress) -> Result<(), ToolError> {
    let fail = |e: rust_xlsxwriter::XlsxError| ToolError::Write(out.to_path_buf(), e.to_string());
    let mut read_all = Vec::new();
    for (i, f) in files.iter().enumerate() {
        p.step(i, files.len() + 1)?;
        let stem = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        read_all.push((stem, read(f)?));
    }
    let w = Writer::new();
    let mut book = Workbook::new();
    match how {
        Merge::Append { source } => {
            let mut named = Vec::new();
            for (stem, sheets) in &read_all {
                let many = sheets.iter().filter(|s| !s.rows.is_empty()).count() > 1;
                for s in sheets {
                    named.push((if many { format!("{stem} › {}", s.name) } else { stem.clone() }, s));
                }
            }
            let (mut heads, rows) = append(&named, source.is_some());
            if let Some(h) = source {
                heads.insert(0, Data::String(h.clone()));
            }
            let mut all = Vec::with_capacity(rows.len() + 1);
            all.push(heads);
            all.extend(rows);
            let ws = book.add_worksheet();
            w.rows(ws, &all, true).map_err(fail)?;
            ws.set_freeze_panes(1, 0).map_err(fail)?;
        }
        Merge::Sheets => {
            let mut used = Vec::new();
            for (stem, sheets) in &read_all {
                let many = sheets.len() > 1;
                for s in sheets {
                    let name = sheet_name(&if many { format!("{stem} - {}", s.name) } else { stem.clone() }, &used);
                    let ws = book.add_worksheet();
                    ws.set_name(&name).map_err(fail)?;
                    used.push(name);
                    w.rows(ws, &s.rows, false).map_err(fail)?;
                }
            }
            if used.is_empty() {
                book.add_worksheet();
            }
        }
    }
    p.step(files.len(), files.len() + 1)?;
    let tmp = out.with_extension("xlsx.part");
    book.save(&tmp).map_err(fail)?;
    std::fs::rename(&tmp, out).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        ToolError::Write(out.to_path_buf(), e.to_string())
    })?;
    p.step(1, 1)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn csv_reads_as_people_save_it() {
        assert_eq!(parse_csv("a,b\n1,\"x, \"\"y\"\"\"\r\n"), vec![vec!["a", "b"], vec!["1", "x, \"y\""]]);
        assert_eq!(parse_csv("a;b;c\n1;2;3"), vec![vec!["a", "b", "c"], vec!["1", "2", "3"]]);
        assert_eq!(parse_csv("\"line\nbreak\",z\n\n"), vec![vec!["line\nbreak", "z"]]);
        assert_eq!(cell_of_text("0912".into()), Data::String("0912".into()));
        assert_eq!(cell_of_text("12".into()), Data::Int(12));
        assert_eq!(cell_of_text("1.5".into()), Data::Float(1.5));
        assert_eq!(decode(&[0xEF, 0xBB, 0xBF, b'a']), "a");
    }

    #[test]
    fn rows_line_up_by_heading() {
        let a = Sheet { name: "S".into(), rows: vec![vec![Data::String("Tên".into()), Data::String("Tuổi".into())], vec![Data::String("An".into()), Data::Int(3)]] };
        let b = Sheet {
            name: "S".into(),
            rows: vec![
                vec![Data::Empty],
                vec![Data::String("tuổi ".into()), Data::String("Lớp".into()), Data::String("TÊN".into())],
                vec![Data::Int(4), Data::String("1A".into()), Data::String("Bình".into())],
            ],
        };
        let (heads, rows) = append(&[("a".into(), &a), ("b".into(), &b)], true);
        assert_eq!(heads, vec![Data::String("Tên".into()), Data::String("Tuổi".into()), Data::String("Lớp".into())]);
        assert_eq!(rows[0], vec![Data::String("a".into()), Data::String("An".into()), Data::Int(3)]);
        assert_eq!(rows[1], vec![Data::String("b".into()), Data::String("Bình".into()), Data::Int(4), Data::String("1A".into())]);
    }

    #[test]
    fn sheet_names_fit_excel() {
        assert_eq!(sheet_name("a/b:c", &[]), "abc");
        assert_eq!(sheet_name("x", &["X".into()]), "x (2)");
        assert_eq!(sheet_name(&"y".repeat(40), &[]).chars().count(), 31);
    }

    #[test]
    fn spreadsheets_merge_into_a_workbook() {
        let dir = std::env::temp_dir().join(format!("rf-tools-sheets-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.csv");
        let b = dir.join("b.csv");
        std::fs::write(&a, "Name,Age\nAn,3\n").unwrap();
        std::fs::write(&b, "Age;Name\n4;Bình\n").unwrap();
        let cancel = AtomicBool::new(false);
        let p = Progress { report: &|_| {}, cancel: &cancel };
        let out = dir.join("m.xlsx");
        merge(&[a.clone(), b.clone()], &Merge::Append { source: Some("From".into()) }, &out, &p).unwrap();
        let sheets = read(&out).unwrap();
        assert_eq!(sheets.len(), 1);
        assert_eq!(sheets[0].rows.len(), 3);
        assert_eq!(sheets[0].rows[2][1], Data::String("Bình".into()));
        let out2 = dir.join("s.xlsx");
        merge(&[a, b], &Merge::Sheets, &out2, &p).unwrap();
        let names: Vec<String> = read(&out2).unwrap().into_iter().map(|s| s.name).collect();
        assert_eq!(names, vec!["a", "b"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
