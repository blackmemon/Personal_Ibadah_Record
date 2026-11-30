use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// The five daily prayers, in their fixed order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Prayer {
    Fajr,
    Dhuhr,
    Asr,
    Maghrib,
    Isha,
}

impl Prayer {
    pub const ALL: [Prayer; 5] = [Prayer::Fajr, Prayer::Dhuhr, Prayer::Asr, Prayer::Maghrib, Prayer::Isha];

    pub fn name(self) -> &'static str {
        match self {
            Prayer::Fajr => "Fajr",
            Prayer::Dhuhr => "Dhuhr",
            Prayer::Asr => "Asr",
            Prayer::Maghrib => "Maghrib",
            Prayer::Isha => "Isha",
        }
    }

    /// Field id in the query schema.
    pub fn key(self) -> &'static str {
        match self {
            Prayer::Fajr => "fajr",
            Prayer::Dhuhr => "dhuhr",
            Prayer::Asr => "asr",
            Prayer::Maghrib => "maghrib",
            Prayer::Isha => "isha",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Prayer::Fajr => "Al-Subh Al-Sadiq",
            Prayer::Dhuhr => "Bada az-Zawal",
            Prayer::Asr => "Bada Ad-Dhuhr",
            Prayer::Maghrib => "Ghuroob ush-Shams",
            Prayer::Isha => "Al-Layl",
        }
    }

    pub fn time_of_day(self) -> &'static str {
        match self {
            Prayer::Fajr => "Dawn",
            Prayer::Dhuhr => "Noon",
            Prayer::Asr => "Afternoon",
            Prayer::Maghrib => "Sunset",
            Prayer::Isha => "Night",
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_key(key: &str) -> Option<Prayer> {
        Prayer::ALL.into_iter().find(|p| p.key().eq_ignore_ascii_case(key.trim()))
    }
}

/// One day of salah as stored. `id` and `row_version` are 0 for a record that is not stored yet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrayerRecord {
    #[serde(default)]
    pub id: i64,
    pub date: NaiveDate,
    pub fajr: bool,
    pub dhuhr: bool,
    pub asr: bool,
    pub maghrib: bool,
    pub isha: bool,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub row_version: i64,
}

impl PrayerRecord {
    pub fn new(date: NaiveDate) -> Self {
        Self { id: 0, date, fajr: false, dhuhr: false, asr: false, maghrib: false, isha: false, notes: None, row_version: 0 }
    }

    pub fn done(&self, prayer: Prayer) -> bool {
        match prayer {
            Prayer::Fajr => self.fajr,
            Prayer::Dhuhr => self.dhuhr,
            Prayer::Asr => self.asr,
            Prayer::Maghrib => self.maghrib,
            Prayer::Isha => self.isha,
        }
    }

    pub fn set(&mut self, prayer: Prayer, value: bool) {
        match prayer {
            Prayer::Fajr => self.fajr = value,
            Prayer::Dhuhr => self.dhuhr = value,
            Prayer::Asr => self.asr = value,
            Prayer::Maghrib => self.maghrib = value,
            Prayer::Isha => self.isha = value,
        }
    }

    pub fn set_all(&mut self, value: bool) {
        for p in Prayer::ALL {
            self.set(p, value);
        }
    }

    pub fn count(&self) -> u8 {
        Prayer::ALL.iter().filter(|p| self.done(**p)).count() as u8
    }

    pub fn is_complete(&self) -> bool {
        self.count() == 5
    }
}

/// Body of `POST /prayer-records` and `PATCH /prayer-records/{id}`. The server validates it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrayerInput {
    pub date: NaiveDate,
    pub fajr: bool,
    pub dhuhr: bool,
    pub asr: bool,
    pub maghrib: bool,
    pub isha: bool,
    #[serde(default)]
    pub notes: Option<String>,
}

impl From<&PrayerRecord> for PrayerInput {
    fn from(r: &PrayerRecord) -> Self {
        Self { date: r.date, fajr: r.fajr, dhuhr: r.dhuhr, asr: r.asr, maghrib: r.maghrib, isha: r.isha, notes: r.notes.clone() }
    }
}

impl PrayerInput {
    pub fn blank(date: NaiveDate) -> Self {
        Self { date, fajr: false, dhuhr: false, asr: false, maghrib: false, isha: false, notes: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_and_counts() {
        let mut r = PrayerRecord::new(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
        assert_eq!(r.count(), 0);
        r.set(Prayer::Asr, true);
        assert!(r.done(Prayer::Asr) && !r.is_complete());
        r.set_all(true);
        assert!(r.is_complete());
        assert_eq!(Prayer::from_key(" ISHA "), Some(Prayer::Isha));
        assert_eq!(Prayer::from_key("x"), None);
    }

    #[test]
    fn input_rejects_unknown_fields() {
        let json = r#"{"date":"2026-01-01","fajr":true,"dhuhr":true,"asr":true,"maghrib":true,"isha":true,"id":5}"#;
        assert!(serde_json::from_str::<PrayerInput>(json).is_err());
    }
}
