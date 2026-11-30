//! Backend settings of a person (validation lives here, storage in the repository).

use shared::modules::settings::Settings;

use crate::core::{ServiceError, ServiceResult};

pub fn validate(s: &Settings) -> ServiceResult<()> {
    let symbol = s.currency_symbol.trim();
    if symbol.is_empty() || symbol.chars().count() > 8 || symbol.chars().any(|c| c.is_control()) {
        return Err(ServiceError::validation("currency_symbol", "Currency symbol must be 1 to 8 visible characters."));
    }
    if let Some(year) = s.default_view_year {
        if !(1900..=2200).contains(&year) {
            return Err(ServiceError::validation("default_view_year", "Default year must be between 1900 and 2200."));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules() {
        assert!(validate(&Settings::default()).is_ok());
        for bad in [
            Settings { currency_symbol: "".into(), ..Settings::default() },
            Settings { currency_symbol: "TOOLONGSYMBOL".into(), ..Settings::default() },
            Settings { default_view_year: Some(1500), ..Settings::default() },
        ] {
            assert!(validate(&bad).is_err());
        }
    }
}
