//! Small pure formatting helpers needed by both sides.

pub fn group_thousands(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

pub fn format_money(symbol: &str, amount: i64) -> String {
    format!("{symbol} {}", group_thousands(amount))
}

/// Result of the "per day" pace estimate on a prayer card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Projection {
    NoEstimate,
    Complete,
    Days(u64),
}

impl Projection {
    pub fn label(&self) -> String {
        match self {
            Projection::NoEstimate => String::new(),
            Projection::Complete => "Already complete".to_string(),
            Projection::Days(1) => "About 1 day to complete".to_string(),
            Projection::Days(n) => format!("About {} days to complete", group_thousands(*n as i64)),
        }
    }
}

pub fn projection(remaining: u32, per_day: Option<f64>) -> Projection {
    match per_day {
        Some(v) if v.is_finite() && v > 0.0 => {
            if remaining == 0 {
                Projection::Complete
            } else {
                Projection::Days((remaining as f64 / v).ceil() as u64)
            }
        }
        _ => Projection::NoEstimate,
    }
}

pub fn parse_per_day(text: &str) -> Option<f64> {
    let v: f64 = text.trim().parse().ok()?;
    (v.is_finite() && v > 0.0).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouping_and_money() {
        assert_eq!(group_thousands(0), "0");
        assert_eq!(group_thousands(1_234_567), "1,234,567");
        assert_eq!(group_thousands(-4_200), "-4,200");
        assert_eq!(format_money("Rs", 2_500), "Rs 2,500");
    }

    #[test]
    fn projection_rules() {
        assert_eq!(projection(10, None), Projection::NoEstimate);
        assert_eq!(projection(10, Some(0.0)), Projection::NoEstimate);
        assert_eq!(projection(0, Some(2.0)), Projection::Complete);
        assert_eq!(projection(10, Some(3.0)), Projection::Days(4));
        assert_eq!(projection(1, Some(5.0)).label(), "About 1 day to complete");
        assert_eq!(projection(2500, Some(1.0)).label(), "About 2,500 days to complete");
        assert_eq!(parse_per_day(" 2 "), Some(2.0));
        assert_eq!(parse_per_day("x"), None);
    }
}
