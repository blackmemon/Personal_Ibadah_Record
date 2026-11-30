//! Strict CSV parsing and formula-safe CSV export.
//!
//! Parsing never stops at the first problem: every row gets a result so the preview can show
//! all errors at once. A file is only importable when it has no error at all.

use std::collections::HashMap;

use chrono::NaiveDate;

use super::validation::{validate_prayer, validate_sadaqah};
use shared::modules::prayers::{Prayer, PrayerInput, PrayerRecord};
use shared::modules::sadaqah::{SadaqahInput, SadaqahRecord};

pub const MAX_IMPORT_BYTES: usize = 2_000_000;
pub const MAX_IMPORT_ROWS: usize = 50_000;

pub const PRAYER_HEADER: [&str; 7] = ["date", "fajr", "dhuhr", "asr", "maghrib", "isha", "notes"];
pub const SADAQAH_HEADER: [&str; 6] = ["month", "salary", "sadaqah_rate", "planned_sadaqah", "payment_date", "notes"];

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedRow<T> {
    /// 1-based line number in the file (the header is line 1).
    pub line: u64,
    pub record: Result<T, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedCsv<T> {
    pub rows: Vec<ParsedRow<T>>,
    /// Set when the whole file is unusable (bad header, too big, not text).
    pub file_error: Option<String>,
}

impl<T> ParsedCsv<T> {
    fn failed(message: impl Into<String>) -> Self {
        Self { rows: Vec::new(), file_error: Some(message.into()) }
    }

    pub fn error_count(&self) -> usize {
        self.rows.iter().filter(|r| r.record.is_err()).count()
    }

    pub fn is_importable(&self) -> bool {
        self.file_error.is_none() && !self.rows.is_empty() && self.error_count() == 0
    }

    pub fn records(&self) -> Vec<&T> {
        self.rows.iter().filter_map(|r| r.record.as_ref().ok()).collect()
    }
}

fn parse_bool(text: &str) -> Result<bool, String> {
    match text.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "y" => Ok(true),
        "false" | "0" | "no" | "n" => Ok(false),
        other => Err(format!("\"{other}\" is not true or false")),
    }
}

fn parse_date(text: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").map_err(|_| format!("\"{}\" is not a valid date (use YYYY-MM-DD)", text.trim()))
}

fn parse_month(text: &str) -> Result<NaiveDate, String> {
    let t = text.trim();
    if let Ok(d) = NaiveDate::parse_from_str(t, "%Y-%m-%d") {
        return Ok(d);
    }
    NaiveDate::parse_from_str(&format!("{t}-01"), "%Y-%m-%d").map_err(|_| format!("\"{t}\" is not a valid month (use YYYY-MM-DD or YYYY-MM)"))
}

fn parse_whole(field: &str, text: &str) -> Result<i64, String> {
    text.trim().parse::<i64>().map_err(|_| format!("{field} must be a whole number"))
}

fn formula_char(c: char) -> bool {
    matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r')
}

/// Protect against spreadsheet formula injection when exporting free text.
pub fn escape_cell(text: &str) -> String {
    match text.chars().next() {
        Some(c) if formula_char(c) => format!("'{text}"),
        _ => text.to_string(),
    }
}

/// Reverse of [`escape_cell`] so exported notes round-trip.
pub fn unescape_cell(text: &str) -> String {
    let mut chars = text.chars();
    if chars.next() == Some('\'') {
        if let Some(second) = chars.next() {
            if formula_char(second) {
                return text[1..].to_string();
            }
        }
    }
    text.to_string()
}

fn open(data: &[u8], expected: &[&str]) -> Result<csv::Reader<std::io::Cursor<Vec<u8>>>, String> {
    if data.len() > MAX_IMPORT_BYTES {
        return Err("The file is larger than 2 MB.".into());
    }
    let text = std::str::from_utf8(data).map_err(|_| "The file is not valid UTF-8 text.".to_string())?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut reader =
        csv::ReaderBuilder::new().has_headers(true).flexible(false).trim(csv::Trim::None).from_reader(std::io::Cursor::new(text.as_bytes().to_vec()));
    let header: Vec<String> =
        reader.headers().map_err(|_| "The header row could not be read.".to_string())?.iter().map(|h| h.trim().to_ascii_lowercase()).collect();
    if header != expected {
        return Err(format!("The header row must be exactly: {}", expected.join(",")));
    }
    Ok(reader)
}

fn collect<T>(
    mut reader: csv::Reader<std::io::Cursor<Vec<u8>>>,
    key_of: impl Fn(&T) -> String,
    key_label: &str,
    mut build: impl FnMut(&csv::StringRecord) -> Result<T, String>,
) -> ParsedCsv<T> {
    let mut rows = Vec::new();
    let mut seen: HashMap<String, u64> = HashMap::new();
    for result in reader.records() {
        if rows.len() >= MAX_IMPORT_ROWS {
            return ParsedCsv::failed(format!("The file has more than {MAX_IMPORT_ROWS} rows."));
        }
        match result {
            Ok(rec) => {
                let line = rec.position().map(|p| p.line()).unwrap_or(0);
                let record = build(&rec).and_then(|item| {
                    let key = key_of(&item);
                    if let Some(first) = seen.get(&key) {
                        return Err(format!("Duplicate {key_label} {key} (first used on line {first})"));
                    }
                    seen.insert(key, line);
                    Ok(item)
                });
                rows.push(ParsedRow { line, record });
            }
            Err(e) => {
                let line = e.position().map(|p| p.line()).unwrap_or(0);
                rows.push(ParsedRow { line, record: Err("The row has the wrong number of columns".into()) });
            }
        }
    }
    ParsedCsv { rows, file_error: None }
}

fn note_from(cell: &str) -> Option<String> {
    let t = cell.trim();
    if t.is_empty() {
        None
    } else {
        Some(unescape_cell(t))
    }
}

pub fn parse_prayers(data: &[u8], today: NaiveDate, future_planning: bool) -> ParsedCsv<PrayerInput> {
    let reader = match open(data, &PRAYER_HEADER) {
        Ok(r) => r,
        Err(e) => return ParsedCsv::failed(e),
    };
    collect(
        reader,
        |r: &PrayerInput| r.date.to_string(),
        "date",
        |rec| {
            let mut record = PrayerInput::blank(parse_date(&rec[0])?);
            for (i, prayer) in Prayer::ALL.iter().enumerate() {
                let value = parse_bool(&rec[i + 1]).map_err(|e| format!("{}: {e}", prayer.name()))?;
                match prayer {
                    Prayer::Fajr => record.fajr = value,
                    Prayer::Dhuhr => record.dhuhr = value,
                    Prayer::Asr => record.asr = value,
                    Prayer::Maghrib => record.maghrib = value,
                    Prayer::Isha => record.isha = value,
                }
            }
            record.notes = note_from(&rec[6]);
            validate_prayer(&mut record, today, future_planning).map_err(|e| e.message)?;
            Ok(record)
        },
    )
}

pub fn parse_sadaqah(data: &[u8]) -> ParsedCsv<SadaqahInput> {
    let reader = match open(data, &SADAQAH_HEADER) {
        Ok(r) => r,
        Err(e) => return ParsedCsv::failed(e),
    };
    collect(
        reader,
        |r: &SadaqahInput| r.month.to_string(),
        "month",
        |rec| {
            let month = parse_month(&rec[0])?;
            let rate = match rec[2].trim() {
                "" => None,
                t => Some(t.parse::<f64>().map_err(|_| "sadaqah_rate must be a number".to_string())?),
            };
            let payment = match rec[4].trim() {
                "" => None,
                t => Some(parse_date(t)?),
            };
            let mut record = SadaqahInput {
                month,
                salary: parse_whole("salary", &rec[1])?,
                sadaqah_rate: rate,
                planned_sadaqah: parse_whole("planned_sadaqah", &rec[3])?,
                payment_date: payment,
                notes: note_from(&rec[5]),
            };
            validate_sadaqah(&mut record).map_err(|e| e.message)?;
            Ok(record)
        },
    )
}

fn finish(writer: csv::Writer<Vec<u8>>) -> String {
    let bytes = writer.into_inner().unwrap_or_default();
    String::from_utf8(bytes).unwrap_or_default()
}

pub fn export_prayers(records: &[PrayerRecord]) -> String {
    let mut sorted: Vec<&PrayerRecord> = records.iter().collect();
    sorted.sort_by_key(|r| r.date);
    let mut w = csv::Writer::from_writer(Vec::new());
    let _ = w.write_record(PRAYER_HEADER);
    for r in sorted {
        let mut row = vec![r.date.to_string()];
        row.extend(Prayer::ALL.iter().map(|p| r.done(*p).to_string()));
        row.push(r.notes.as_deref().map(escape_cell).unwrap_or_default());
        let _ = w.write_record(&row);
    }
    finish(w)
}

pub fn export_sadaqah(records: &[SadaqahRecord]) -> String {
    let mut sorted: Vec<&SadaqahRecord> = records.iter().collect();
    sorted.sort_by_key(|r| r.month);
    let mut w = csv::Writer::from_writer(Vec::new());
    let _ = w.write_record(SADAQAH_HEADER);
    for r in sorted {
        let _ = w.write_record([
            r.month.to_string(),
            r.salary.to_string(),
            r.sadaqah_rate.map(|v| v.to_string()).unwrap_or_default(),
            r.planned_sadaqah.to_string(),
            r.payment_date.map(|d| d.to_string()).unwrap_or_default(),
            r.notes.as_deref().map(escape_cell).unwrap_or_default(),
        ]);
    }
    finish(w)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }
    const TODAY: (i32, u32, u32) = (2026, 11, 28);
    fn today() -> NaiveDate {
        d(TODAY.0, TODAY.1, TODAY.2)
    }

    const P_HEAD: &str = "date,fajr,dhuhr,asr,maghrib,isha,notes\n";

    #[test]
    fn parses_valid_prayer_file() {
        let csv = format!("{P_HEAD}2026-11-26,true,true,false,true,true,\n2026-11-27,1,0,1,0,1,good day\n");
        let p = parse_prayers(csv.as_bytes(), today(), false);
        assert!(p.is_importable());
        let recs = p.records();
        assert_eq!(recs.len(), 2);
        assert!(!recs[0].asr);
        assert_eq!(recs[1].notes.as_deref(), Some("good day"));
        assert_eq!(p.rows[0].line, 2);
    }

    #[test]
    fn rejects_bad_header_and_encoding() {
        let p = parse_prayers(b"day,fajr\n", today(), false);
        assert!(p.file_error.is_some());
        let p = parse_prayers(&[0xff, 0xfe, 0x00], today(), false);
        assert!(p.file_error.is_some());
        let big = vec![b'a'; MAX_IMPORT_BYTES + 1];
        assert!(parse_prayers(&big, today(), false).file_error.is_some());
    }

    #[test]
    fn accepts_utf8_bom() {
        let csv = format!("\u{feff}{P_HEAD}2026-11-26,true,true,true,true,true,\n");
        assert!(parse_prayers(csv.as_bytes(), today(), false).is_importable());
    }

    #[test]
    fn reports_every_bad_row_with_its_line() {
        let csv = format!(
            "{P_HEAD}2026-13-40,true,true,true,true,true,\n2026-11-26,maybe,true,true,true,true,\n2026-11-25,true,true\n2026-11-24,true,true,true,true,true,\n"
        );
        let p = parse_prayers(csv.as_bytes(), today(), false);
        assert!(!p.is_importable());
        assert_eq!(p.error_count(), 3);
        assert!(p.rows[0].record.as_ref().unwrap_err().contains("valid date"));
        assert!(p.rows[1].record.as_ref().unwrap_err().contains("Fajr"));
        assert!(p.rows[2].record.as_ref().unwrap_err().contains("columns"));
        assert!(p.rows[3].record.is_ok());
        assert_eq!(p.rows[3].line, 5);
    }

    #[test]
    fn duplicate_dates_in_file_are_errors() {
        let csv = format!("{P_HEAD}2026-11-26,true,true,true,true,true,\n2026-11-26,false,false,false,false,false,\n");
        let p = parse_prayers(csv.as_bytes(), today(), false);
        assert_eq!(p.error_count(), 1);
        assert!(p.rows[1].record.as_ref().unwrap_err().contains("Duplicate"));
    }

    #[test]
    fn future_rows_follow_the_setting() {
        let csv = format!("{P_HEAD}2026-12-25,true,true,true,true,true,\n");
        assert!(!parse_prayers(csv.as_bytes(), today(), false).is_importable());
        assert!(parse_prayers(csv.as_bytes(), today(), true).is_importable());
    }

    #[test]
    fn empty_file_is_not_importable() {
        assert!(!parse_prayers(P_HEAD.as_bytes(), today(), false).is_importable());
    }

    const S_HEAD: &str = "month,salary,sadaqah_rate,planned_sadaqah,payment_date,notes\n";

    #[test]
    fn parses_sadaqah_file() {
        let csv = format!("{S_HEAD}2026-11-01,100000,0.025,2500,2026-11-15,\n2026-10,90000,,0,,note\n");
        let p = parse_sadaqah(csv.as_bytes());
        assert!(p.is_importable(), "{:?}", p.rows);
        let recs = p.records();
        assert_eq!(recs[0].sadaqah_rate, Some(0.025));
        assert_eq!(recs[0].payment_date, Some(d(2026, 11, 15)));
        assert_eq!(recs[1].month, d(2026, 10, 1));
        assert_eq!(recs[1].sadaqah_rate, None);
    }

    #[test]
    fn sadaqah_row_errors() {
        let csv = format!(
            "{S_HEAD}2026-11-01,abc,0.1,1,,\n2026-10-01,100,2.5,1,,\n2026-09-01,100,0.1,1,2026-08-01,\n2026-08-01,100,0.1,-1,,\n2026-07-01,100,0.1,1,,\n"
        );
        let p = parse_sadaqah(csv.as_bytes());
        assert_eq!(p.error_count(), 4);
        assert!(p.rows[4].record.is_ok());
        assert!(!p.is_importable());
    }

    #[test]
    fn sadaqah_duplicate_months_are_errors_even_with_different_days() {
        let csv = format!("{S_HEAD}2026-08-01,100,0.1,1,,\n2026-08-15,100,0.1,1,,\n");
        let p = parse_sadaqah(csv.as_bytes());
        assert_eq!(p.error_count(), 1);
        assert!(p.rows[1].record.as_ref().unwrap_err().contains("Duplicate"));
    }

    #[test]
    fn export_prayer_round_trips() {
        let mut a = PrayerRecord::new(d(2026, 11, 2));
        a.fajr = true;
        a.notes = Some("=HYPERLINK(\"x\")".into());
        let mut b = PrayerRecord::new(d(2026, 11, 1));
        b.isha = true;
        b.notes = Some("hello, \"world\"".into());
        let text = export_prayers(&[a.clone(), b.clone()]);
        assert!(text.starts_with("date,fajr"));
        assert!(text.contains("'=HYPERLINK"));
        let back = parse_prayers(text.as_bytes(), today(), false);
        assert!(back.is_importable(), "{:?}", back.rows);
        let recs = back.records();
        assert_eq!(recs[0].date, d(2026, 11, 1)); // sorted ascending
        assert_eq!(recs[0].notes, b.notes);
        assert_eq!(recs[1].notes, a.notes);
        assert!(recs[1].fajr);
    }

    #[test]
    fn export_sadaqah_round_trips() {
        let r = SadaqahRecord {
            id: 7,
            month: d(2026, 11, 1),
            salary: 100_000,
            sadaqah_rate: Some(0.025),
            planned_sadaqah: 2_500,
            payment_date: Some(d(2026, 11, 15)),
            notes: Some("+bonus".into()),
            row_version: 0,
        };
        let text = export_sadaqah(std::slice::from_ref(&r));
        let back = parse_sadaqah(text.as_bytes());
        assert!(back.is_importable(), "{:?}", back.rows);
        let got = back.records()[0].clone();
        assert_eq!(got, SadaqahInput::from(&r));
    }

    #[test]
    fn escape_cell_only_touches_formula_starts() {
        assert_eq!(escape_cell("plain"), "plain");
        for s in ["=1+1", "+1", "-1", "@SUM"] {
            assert_eq!(escape_cell(s), format!("'{s}"));
            assert_eq!(unescape_cell(&escape_cell(s)), s);
        }
        assert_eq!(unescape_cell("'quoted"), "'quoted");
    }
}
