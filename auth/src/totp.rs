use rand::RngCore;
use sha2::{Digest, Sha256};
use totp_rs::{Algorithm, Secret, TOTP};

use crate::error::{AuthError, AuthResult};

const ISSUER: &str = "Personal Ibadah Record";

fn build(secret_b32: &str, account: &str) -> AuthResult<TOTP> {
    let bytes = Secret::Encoded(secret_b32.to_string()).to_bytes().map_err(|_| AuthError::Internal("bad totp secret".into()))?;
    TOTP::new(Algorithm::SHA1, 6, 1, 30, bytes, Some(ISSUER.to_string()), account.to_string()).map_err(|e| AuthError::Internal(format!("totp: {e}")))
}

/// A new random secret, base32 encoded.
pub fn new_totp_secret() -> String {
    Secret::generate_secret().to_encoded().to_string()
}

pub fn otpauth_url(secret_b32: &str, account: &str) -> AuthResult<String> {
    Ok(build(secret_b32, account)?.get_url())
}

/// True when `code` is the current authenticator code (one step of clock drift allowed).
pub fn check_totp(secret_b32: &str, account: &str, code: &str) -> AuthResult<bool> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return Ok(false);
    }
    build(secret_b32, account)?.check_current(&code).map_err(|e| AuthError::Internal(e.to_string()))
}

/// Ten one-time recovery codes like `a1b2-c3d4`.
pub fn generate_recovery_codes() -> Vec<String> {
    (0..10)
        .map(|_| {
            let mut b = [0u8; 4];
            rand::rngs::OsRng.fill_bytes(&mut b);
            let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
            format!("{}-{}", &hex[..4], &hex[4..])
        })
        .collect()
}

pub fn hash_recovery_code(code: &str) -> String {
    let clean: String = code.trim().to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    Sha256::digest(clean.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_code_is_accepted_and_garbage_is_not() {
        let secret = new_totp_secret();
        let totp = build(&secret, "sara").unwrap();
        let now = totp.generate_current().unwrap();
        assert!(check_totp(&secret, "sara", &now).unwrap());
        assert!(check_totp(&secret, "sara", &format!(" {} {} ", &now[..3], &now[3..])).unwrap());
        assert!(!check_totp(&secret, "sara", "000000").unwrap_or(false) || now == "000000");
        assert!(!check_totp(&secret, "sara", "12345").unwrap());
        assert!(!check_totp(&secret, "sara", "abcdef").unwrap());
        assert!(otpauth_url(&secret, "sara").unwrap().starts_with("otpauth://totp/"));
    }

    #[test]
    fn recovery_codes() {
        let codes = generate_recovery_codes();
        assert_eq!(codes.len(), 10);
        assert!(codes.iter().all(|c| c.len() == 9 && c.as_bytes()[4] == b'-'));
        assert_eq!(hash_recovery_code("A1B2-C3D4"), hash_recovery_code(" a1b2c3d4 "));
        assert_ne!(hash_recovery_code(&codes[0]), hash_recovery_code(&codes[1]));
    }
}
