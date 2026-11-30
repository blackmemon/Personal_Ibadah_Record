use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// One month of the sadaqah plan. Money is whole currency units; `month` is always the first of the month.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SadaqahRecord {
    #[serde(default)]
    pub id: i64,
    pub month: NaiveDate,
    pub salary: i64,
    /// A fraction between 0 and 1 (0.025 means 2.5%).
    pub sadaqah_rate: Option<f64>,
    pub planned_sadaqah: i64,
    pub payment_date: Option<NaiveDate>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub row_version: i64,
}

impl SadaqahRecord {
    pub fn is_paid(&self) -> bool {
        self.payment_date.is_some()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SadaqahInput {
    pub month: NaiveDate,
    pub salary: i64,
    pub sadaqah_rate: Option<f64>,
    pub planned_sadaqah: i64,
    pub payment_date: Option<NaiveDate>,
    #[serde(default)]
    pub notes: Option<String>,
}

impl From<&SadaqahRecord> for SadaqahInput {
    fn from(r: &SadaqahRecord) -> Self {
        Self {
            month: r.month,
            salary: r.salary,
            sadaqah_rate: r.sadaqah_rate,
            planned_sadaqah: r.planned_sadaqah,
            payment_date: r.payment_date,
            notes: r.notes.clone(),
        }
    }
}
